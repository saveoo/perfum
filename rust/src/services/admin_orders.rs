use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{NaiveDate, TimeZone};
use chrono_tz::Africa::Cairo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;

use crate::{error::AppError, routes::AppState, services::admin::AdminActor};

const STATUSES: [&str; 5] = ["new", "confirmed", "shipped", "delivered", "cancelled"];

#[derive(Debug, Deserialize)]
pub struct OrderFilters {
    q: Option<String>,
    status: Option<String>,
    from: Option<String>,
    to: Option<String>,
    page: Option<i64>,
    limit: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderPage {
    orders: Vec<Value>,
    total: i64,
    page: i64,
    page_size: i64,
    pages: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusInput {
    status: String,
    #[serde(default)]
    note: String,
}

#[derive(Debug, Deserialize)]
pub struct NoteInput {
    note: String,
}

fn date_bounds(date: &str) -> Result<(String, String), AppError> {
    let parsed = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest("صيغة التاريخ غير صحيحة؛ استخدم YYYY-MM-DD."))?;
    let next = parsed
        .succ_opt()
        .ok_or(AppError::BadRequest("التاريخ غير صالح."))?;
    let start = Cairo
        .from_local_datetime(&parsed.and_hms_opt(0, 0, 0).unwrap())
        .single()
        .ok_or(AppError::BadRequest("تعذّر تفسير التاريخ بتوقيت القاهرة."))?;
    let end = Cairo
        .from_local_datetime(&next.and_hms_opt(0, 0, 0).unwrap())
        .single()
        .ok_or(AppError::BadRequest("تعذّر تفسير التاريخ بتوقيت القاهرة."))?;
    Ok((
        start.with_timezone(&chrono::Utc).to_rfc3339(),
        end.with_timezone(&chrono::Utc).to_rfc3339(),
    ))
}

fn filters(filters: &OrderFilters) -> Result<(String, Vec<String>), AppError> {
    let mut clauses = Vec::new();
    let mut params = Vec::new();
    if let Some(q) = filters
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let q = q.chars().take(100).collect::<String>();
        clauses
            .push("(CAST(id AS TEXT) LIKE ? OR customer_name LIKE ? OR phone LIKE ?)".to_owned());
        let like = format!("%{q}%");
        params.extend([like.clone(), like.clone(), like]);
    }
    if let Some(status) = filters
        .status
        .as_deref()
        .filter(|s| !s.is_empty() && *s != "all")
    {
        if !STATUSES.contains(&status) {
            return Err(AppError::BadRequest("مرشح الحالة غير صالح."));
        }
        clauses.push("status = ?".to_owned());
        params.push(status.to_owned());
    }
    if filters.from.is_some() ^ filters.to.is_some() {
        // A one-sided date range is supported below.
    }
    if let Some(from) = filters.from.as_deref().filter(|s| !s.is_empty()) {
        let (start, _) = date_bounds(from)?;
        clauses.push("created_at >= ?".to_owned());
        params.push(start);
    }
    if let Some(to) = filters.to.as_deref().filter(|s| !s.is_empty()) {
        let (_, end) = date_bounds(to)?;
        clauses.push("created_at < ?".to_owned());
        params.push(end);
    }
    if let (Some(from), Some(to)) = (
        filters.from.as_deref().filter(|value| !value.is_empty()),
        filters.to.as_deref().filter(|value| !value.is_empty()),
    ) {
        let first = NaiveDate::parse_from_str(from, "%Y-%m-%d")
            .map_err(|_| AppError::BadRequest("صيغة التاريخ غير صحيحة."))?;
        let last = NaiveDate::parse_from_str(to, "%Y-%m-%d")
            .map_err(|_| AppError::BadRequest("صيغة التاريخ غير صحيحة."))?;
        if first > last || (last - first).num_days() > 3660 {
            return Err(AppError::BadRequest(
                "نطاق التاريخ غير صالح أو أطول من المسموح.",
            ));
        }
    }
    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };
    Ok((where_sql, params))
}

pub(crate) fn serialize_order(row: &sqlx::sqlite::SqliteRow) -> Result<Value, AppError> {
    let items: String = row.try_get("items_json")?;
    let items: Value = serde_json::from_str(&items).unwrap_or_else(|_| Value::Array(vec![]));
    let gift_message: String = row.try_get("gift_message").unwrap_or_default();
    let is_gift: i64 = row.try_get("is_gift").unwrap_or(0);
    Ok(serde_json::json!({
        "id": row.try_get::<i64,_>("id")?,
        "name": row.try_get::<String,_>("customer_name")?,
        "phone": row.try_get::<String,_>("phone")?,
        "governorate": row.try_get::<String,_>("governorate")?,
        "address": row.try_get::<String,_>("address")?,
        "notes": row.try_get::<String,_>("notes").unwrap_or_default(),
        "giftMessage": gift_message,
        "isGift": is_gift != 0,
        "items": items,
        "subtotal": row.try_get::<i64,_>("subtotal")?,
        "discountCode": row.try_get::<String,_>("discount_code").unwrap_or_default(),
        "discountAmount": row.try_get::<i64,_>("discount_amount").unwrap_or(0),
        "shippingFee": row.try_get::<i64,_>("shipping_fee")?,
        "total": row.try_get::<i64,_>("total")?,
        "status": row.try_get::<String,_>("status")?,
        "createdAt": row.try_get::<String,_>("created_at")?
    }))
}

pub async fn list(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
    Query(query): Query<OrderFilters>,
) -> Result<Json<OrderPage>, AppError> {
    let (where_sql, params) = filters(&query)?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.limit.unwrap_or(25).clamp(1, 100);
    let count_sql = format!("SELECT COUNT(*) FROM orders{where_sql}");
    let total: i64 = {
        let mut q = sqlx::query_scalar::<_, i64>(&count_sql);
        for p in &params {
            q = q.bind(p);
        }
        q.fetch_one(&state.db).await?
    };
    let list_sql = format!("SELECT * FROM orders{where_sql} ORDER BY id DESC LIMIT ? OFFSET ?");
    let mut q = sqlx::query(&list_sql);
    for p in &params {
        q = q.bind(p);
    }
    let rows = q
        .bind(page_size)
        .bind((page - 1) * page_size)
        .fetch_all(&state.db)
        .await?;
    let orders = rows
        .iter()
        .map(serialize_order)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(OrderPage {
        orders,
        total,
        page,
        page_size,
        pages: (total + page_size - 1) / page_size,
    }))
}

pub async fn detail(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("رقم الطلب غير صالح."));
    }
    let row = sqlx::query("SELECT o.*, u.email AS customer_email FROM orders o LEFT JOIN users u ON u.id=o.user_id WHERE o.id=?")
        .bind(id).fetch_optional(&state.db).await?
        .ok_or(AppError::NotFound("الطلب غير موجود."))?;
    let mut order = serialize_order(&row)?;
    order["customerEmail"] = Value::String(
        row.try_get::<Option<String>, _>("customer_email")?
            .unwrap_or_default(),
    );
    let history = sqlx::query("SELECT old_status,new_status,note,created_at FROM order_status_history WHERE order_id=? ORDER BY id DESC")
        .bind(id).fetch_all(&state.db).await?;
    order["statusHistory"] = Value::Array(
        history
            .iter()
            .map(|r| {
                serde_json::json!({
                    "oldStatus": r.try_get::<String,_>("old_status").unwrap_or_default(),
                    "newStatus": r.try_get::<String,_>("new_status").unwrap_or_default(),
                    "note": r.try_get::<String,_>("note").unwrap_or_default(),
                    "createdAt": r.try_get::<String,_>("created_at").unwrap_or_default()
                })
            })
            .collect(),
    );
    let notes = sqlx::query(
        "SELECT id,note,created_at FROM order_internal_notes WHERE order_id=? ORDER BY id DESC",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    order["internalNotes"] = Value::Array(
        notes
            .iter()
            .map(|r| {
                serde_json::json!({
                    "id": r.try_get::<i64,_>("id").unwrap_or_default(),
                    "note": r.try_get::<String,_>("note").unwrap_or_default(),
                    "createdAt": r.try_get::<String,_>("created_at").unwrap_or_default()
                })
            })
            .collect(),
    );
    Ok(Json(serde_json::json!({"order":order})))
}

pub async fn add_note(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<i64>,
    Json(input): Json<NoteInput>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let note = input.note.trim();
    if id <= 0 || note.chars().count() < 2 || note.chars().count() > 2000 {
        return Err(AppError::BadRequest("اكتب ملاحظة من حرفين إلى 2000 حرف."));
    }
    let mut tx = state.db.begin().await?;
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE id=?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if exists == 0 {
        return Err(AppError::NotFound("الطلب غير موجود."));
    }
    let now = crate::services::orders::utc_now();
    let result =
        sqlx::query("INSERT INTO order_internal_notes(order_id,note,created_at) VALUES(?,?,?)")
            .bind(id)
            .bind(note)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
    sqlx::query("INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at) VALUES(?,?,?,?,?,?)")
        .bind(actor.user_id).bind(&actor.name).bind(&actor.role).bind("order_note_added").bind(id.to_string()).bind(&now)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({"ok":true,"id":result.last_insert_rowid(),"createdAt":now})),
    ))
}

pub async fn update_status(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<i64>,
    Json(input): Json<StatusInput>,
) -> Result<Json<Value>, AppError> {
    let new_status = input.status.trim();
    let note = input.note.trim();
    if id <= 0 || !STATUSES.contains(&new_status) || note.chars().count() > 500 {
        return Err(AppError::BadRequest("حالة الطلب أو الملاحظة غير صالحة."));
    }
    let mut tx = state.db.begin().await?;
    let row = sqlx::query("SELECT status,items_json FROM orders WHERE id=?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound("الطلب غير موجود."))?;
    let old_status: String = row.try_get("status")?;
    if old_status == new_status {
        tx.commit().await?;
        return Ok(Json(
            serde_json::json!({"ok":true,"id":id,"status":new_status}),
        ));
    }
    let items_raw: String = row.try_get("items_json")?;
    let items: Value = serde_json::from_str(&items_raw)
        .map_err(|_| AppError::Conflict("بيانات منتجات الطلب غير صالحة؛ لم يتغير الطلب."))?;
    if old_status != "cancelled" && new_status == "cancelled" {
        if let Some(items) = items.as_array() {
            for item in items {
                let pid = item.get("id").and_then(Value::as_str).unwrap_or_default();
                let qty = item.get("qty").and_then(Value::as_i64).unwrap_or(0);
                if !pid.is_empty() && qty > 0 {
                    sqlx::query("UPDATE products SET stock=stock+? WHERE id=?")
                        .bind(qty)
                        .bind(pid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
    } else if old_status == "cancelled" && new_status != "cancelled" {
        if let Some(items) = items.as_array() {
            for item in items {
                let pid = item.get("id").and_then(Value::as_str).unwrap_or_default();
                let qty = item.get("qty").and_then(Value::as_i64).unwrap_or(0);
                if !pid.is_empty() && qty > 0 {
                    let changed =
                        sqlx::query("UPDATE products SET stock=stock-? WHERE id=? AND stock>=?")
                            .bind(qty)
                            .bind(pid)
                            .bind(qty)
                            .execute(&mut *tx)
                            .await?;
                    if changed.rows_affected() != 1 {
                        return Err(AppError::Conflict(
                            "لا يمكن إعادة تفعيل الطلب: المخزون الحالي لا يكفي.",
                        ));
                    }
                }
            }
        }
    }
    let now = crate::services::orders::utc_now();
    sqlx::query("UPDATE orders SET status=? WHERE id=?")
        .bind(new_status)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO order_status_history(order_id,old_status,new_status,note,created_at) VALUES(?,?,?,?,?)")
        .bind(id).bind(&old_status).bind(new_status).bind(note).bind(&now).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at) VALUES(?,?,?,?,?,?)")
        .bind(actor.user_id).bind(&actor.name).bind(&actor.role).bind("order_status_changed").bind(format!("{id}:{old_status}->{new_status}")).bind(&now)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(
        serde_json::json!({"ok":true,"id":id,"status":new_status}),
    ))
}

fn csv_cell(value: &str) -> String {
    let safe = if value
        .chars()
        .next()
        .is_some_and(|ch| matches!(ch, '=' | '+' | '-' | '@' | '\t' | '\r'))
    {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

pub async fn export(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
) -> Result<Response, AppError> {
    let rows = sqlx::query(
        "SELECT id,customer_name,phone,governorate,address,subtotal,discount_code,discount_amount,shipping_fee,total,status,created_at FROM orders ORDER BY id DESC"
    ).fetch_all(&state.db).await?;
    let mut csv = String::from(
        "id,customer_name,phone,governorate,address,subtotal,discount_code,discount_amount,shipping_fee,total,status,created_at\r\n",
    );
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let values = [
            row.try_get::<String, _>("customer_name")?,
            row.try_get::<String, _>("phone")?,
            row.try_get::<String, _>("governorate")?,
            row.try_get::<String, _>("address")?,
            row.try_get::<i64, _>("subtotal")?.to_string(),
            row.try_get::<String, _>("discount_code")
                .unwrap_or_default(),
            row.try_get::<i64, _>("discount_amount")
                .unwrap_or(0)
                .to_string(),
            row.try_get::<i64, _>("shipping_fee")?.to_string(),
            row.try_get::<i64, _>("total")?.to_string(),
            row.try_get::<String, _>("status")?,
            row.try_get::<String, _>("created_at")?,
        ];
        csv.push_str(&id.to_string());
        for value in values {
            csv.push(',');
            csv.push_str(&csv_cell(&value));
        }
        csv.push_str("\r\n");
    }
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"saja-orders.csv\""),
    );
    Ok(response)
}


#[cfg(test)]
mod filter_tests {
    use super::{OrderFilters, filters};

    #[test]
    fn empty_date_query_parameters_are_treated_as_unset() {
        let query = OrderFilters {
            q: None,
            status: Some("all".to_owned()),
            from: Some(String::new()),
            to: Some(String::new()),
            page: Some(1),
            limit: Some(25),
        };
        let (where_sql, params) = filters(&query).unwrap();
        assert!(where_sql.is_empty());
        assert!(params.is_empty());
    }

    #[test]
    fn valid_date_range_is_accepted() {
        let query = OrderFilters {
            q: None,
            status: None,
            from: Some("2026-12-01".to_owned()),
            to: Some("2026-12-02".to_owned()),
            page: None,
            limit: None,
        };
        let (where_sql, params) = filters(&query).unwrap();
        assert!(where_sql.contains("created_at >= ?"));
        assert!(where_sql.contains("created_at < ?"));
        assert_eq!(params.len(), 2);
    }
}
