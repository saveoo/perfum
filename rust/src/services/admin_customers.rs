use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;

use crate::{
    error::AppError,
    routes::AppState,
    services::{admin::AdminActor, admin_orders::serialize_order},
};

#[derive(Debug, Deserialize)]
pub struct CustomerFilters {
    q: Option<String>,
    page: Option<i64>,
    limit: Option<i64>,
}

fn normalize_phone(value: &str) -> String {
    value
        .chars()
        .filter_map(|ch| match ch {
            '٠'..='٩' => char::from_u32('0' as u32 + (ch as u32 - '٠' as u32)),
            '۰'..='۹' => char::from_u32('0' as u32 + (ch as u32 - '۰' as u32)),
            ' ' | '-' | '(' | ')' => None,
            other if other.is_ascii_digit() => Some(other),
            _ => None,
        })
        .collect()
}

pub async fn list(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
    Query(query): Query<CustomerFilters>,
) -> Result<Json<Value>, AppError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.limit.unwrap_or(25).clamp(1, 100);
    let search = query
        .q
        .as_deref()
        .unwrap_or("")
        .trim()
        .chars()
        .take(100)
        .collect::<String>();
    let mut clauses = Vec::new();
    let mut params = Vec::new();
    if !search.is_empty() {
        let like = format!("%{search}%");
        clauses.push("(customer_name LIKE ? OR phone LIKE ?)".to_owned());
        params.push(like.clone());
        params.push(like);
        let normalized = normalize_phone(&search);
        if !normalized.is_empty() && normalized != search {
            clauses.pop();
            clauses.push("(customer_name LIKE ? OR phone LIKE ? OR phone LIKE ?)".to_owned());
            params.push(format!("%{normalized}%"));
        }
    }
    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", clauses.join(" AND "))
    };
    let count_sql =
        format!("SELECT COUNT(*) FROM (SELECT phone FROM orders{where_sql} GROUP BY phone)");
    let total: i64 = {
        let mut q = sqlx::query_scalar::<_, i64>(&count_sql);
        for param in &params {
            q = q.bind(param);
        }
        q.fetch_one(&state.db).await?
    };
    let list_sql = format!(
        "SELECT phone, MAX(customer_name) AS name, COUNT(*) AS orders_count, \
         SUM(CASE WHEN status != 'cancelled' THEN total ELSE 0 END) AS spent, \
         MAX(created_at) AS last_order FROM orders{where_sql} \
         GROUP BY phone ORDER BY last_order DESC LIMIT ? OFFSET ?"
    );
    let rows = {
        let mut q = sqlx::query(&list_sql);
        for param in &params {
            q = q.bind(param);
        }
        q.bind(page_size)
            .bind((page - 1) * page_size)
            .fetch_all(&state.db)
            .await?
    };
    let customers = rows
        .iter()
        .map(|row| {
            Ok::<_, sqlx::Error>(serde_json::json!({
                "phone": row.try_get::<String,_>("phone")?,
                "name": row.try_get::<String,_>("name")?,
                "ordersCount": row.try_get::<i64,_>("orders_count")?,
                "totalSpent": row.try_get::<i64,_>("spent").unwrap_or(0),
                "lastOrder": row.try_get::<String,_>("last_order")?
            }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(serde_json::json!({
        "customers": customers,
        "total": total,
        "page": page,
        "pageSize": page_size,
        "pages": (total + page_size - 1) / page_size
    })))
}

pub async fn detail(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
    Path(raw_phone): Path<String>,
) -> Result<Json<Value>, AppError> {
    let phone = normalize_phone(&raw_phone);
    if phone.is_empty() || phone.len() > 20 {
        return Err(AppError::BadRequest("رقم الموبايل غير صالح."));
    }
    let rows = sqlx::query("SELECT * FROM orders WHERE phone=? ORDER BY id DESC")
        .bind(&phone)
        .fetch_all(&state.db)
        .await?;
    if rows.is_empty() {
        return Err(AppError::NotFound("لا يوجد سجل لهذا العميل."));
    }
    let orders = rows
        .iter()
        .map(serialize_order)
        .collect::<Result<Vec<_>, _>>()?;
    let name = orders
        .first()
        .and_then(|o| o.get("name"))
        .cloned()
        .unwrap_or(Value::Null);
    let total_spent: i64 = orders
        .iter()
        .filter(|o| o.get("status").and_then(Value::as_str) != Some("cancelled"))
        .filter_map(|o| o.get("total").and_then(Value::as_i64))
        .sum();
    Ok(Json(serde_json::json!({
        "customer": {
            "name": name,
            "phone": phone,
            "ordersCount": orders.len(),
            "totalSpent": total_spent,
            "orders": orders
        }
    })))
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
) -> Result<axum::response::Response, AppError> {
    use axum::{
        http::{HeaderValue, header},
        response::IntoResponse,
    };
    let rows = sqlx::query(
        "SELECT phone, MAX(customer_name) AS name, COUNT(*) AS orders_count,
         SUM(CASE WHEN status != 'cancelled' THEN total ELSE 0 END) AS spent,
         MAX(created_at) AS last_order FROM orders GROUP BY phone ORDER BY last_order DESC",
    )
    .fetch_all(&state.db)
    .await?;
    let mut csv = String::from("phone,customer_name,orders_count,total_spent,last_order\r\n");
    for row in rows {
        let values = [
            row.try_get::<String, _>("phone")?,
            row.try_get::<String, _>("name")?,
            row.try_get::<i64, _>("orders_count")?.to_string(),
            row.try_get::<i64, _>("spent").unwrap_or(0).to_string(),
            row.try_get::<String, _>("last_order")?,
        ];
        csv.push_str(
            &values
                .iter()
                .map(|v| csv_cell(v))
                .collect::<Vec<_>>()
                .join(","),
        );
        csv.push_str("\r\n");
    }
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"saja-customers.csv\""),
    );
    Ok(response)
}
