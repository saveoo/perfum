use axum::{
    Extension, Json,
    extract::{Query, State},
};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Africa::Cairo;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::BTreeMap;

use crate::{error::AppError, routes::AppState, services::admin::AdminActor};

#[derive(Debug, Deserialize)]
pub struct ReportRange {
    #[serde(rename = "from")]
    from_date: Option<String>,
    #[serde(rename = "to")]
    to_date: Option<String>,
}

fn parse_date(value: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| AppError::BadRequest("صيغة التاريخ غير صالحة. استخدم YYYY-MM-DD."))
}

fn cairo_bounds(from: NaiveDate, to: NaiveDate) -> Result<(String, String), AppError> {
    let start_local = Cairo
        .from_local_datetime(&from.and_hms_opt(0, 0, 0).expect("valid midnight"))
        .single()
        .ok_or(AppError::BadRequest("تعذّر تفسير تاريخ بداية التقرير."))?;
    let end_date = to
        .succ_opt()
        .ok_or(AppError::BadRequest("تاريخ نهاية التقرير غير صالح."))?;
    let end_local = Cairo
        .from_local_datetime(&end_date.and_hms_opt(0, 0, 0).expect("valid midnight"))
        .single()
        .ok_or(AppError::BadRequest("تعذّر تفسير تاريخ نهاية التقرير."))?;
    Ok((
        start_local.with_timezone(&Utc).to_rfc3339(),
        end_local.with_timezone(&Utc).to_rfc3339(),
    ))
}

pub async fn summary(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
    Query(query): Query<ReportRange>,
) -> Result<Json<Value>, AppError> {
    let today = Utc::now().with_timezone(&Cairo).date_naive();
    let from = match query.from_date.as_deref() {
        Some(value) if !value.trim().is_empty() => parse_date(value.trim())?,
        _ => today - Duration::days(29),
    };
    let to = match query.to_date.as_deref() {
        Some(value) if !value.trim().is_empty() => parse_date(value.trim())?,
        _ => today,
    };
    if from > to || (to - from).num_days() > 365 {
        return Err(AppError::BadRequest(
            "نطاق التقرير غير صالح. اختر فترة لا تتجاوز 366 يوماً.",
        ));
    }
    let (start_utc, end_utc) = cairo_bounds(from, to)?;
    let rows = sqlx::query(
        "SELECT total,status,created_at,items_json,governorate
         FROM orders
         WHERE julianday(created_at)>=julianday(?) AND julianday(created_at)<julianday(?)
         ORDER BY julianday(created_at) ASC",
    )
    .bind(start_utc)
    .bind(end_utc)
    .fetch_all(&state.db)
    .await?;

    let mut cancelled = 0_i64;
    let mut revenue = 0_i64;
    let mut completed = 0_i64;
    let mut daily = BTreeMap::<String, Value>::new();
    let mut products = BTreeMap::<String, (String, i64, i64)>::new();
    let mut governorates = BTreeMap::<String, (i64, i64)>::new();

    let mut cursor = from;
    while cursor <= to {
        let day = cursor.to_string();
        daily.insert(day.clone(), json!({"date":day,"orders":0,"revenue":0}));
        cursor = cursor
            .succ_opt()
            .ok_or(AppError::BadRequest("تاريخ التقرير غير صالح."))?;
    }

    for row in &rows {
        let status: String = row.try_get("status")?;
        let total: i64 = row.try_get("total").unwrap_or(0);
        let created: String = row.try_get("created_at")?;
        let parsed = DateTime::parse_from_rfc3339(&created)
            .ok()
            .map(|value| value.with_timezone(&Cairo).date_naive());
        let naive = NaiveDateTime::parse_from_str(&created, "%Y-%m-%d %H:%M:%S")
            .or_else(|_| NaiveDateTime::parse_from_str(&created, "%Y-%m-%dT%H:%M:%S"));
        let day = parsed
            .or_else(|| naive.ok().map(|value| value.date()))
            .unwrap_or(from)
            .to_string();
        if let Some(entry) = daily.get_mut(&day) {
            entry["orders"] = json!(entry["orders"].as_i64().unwrap_or(0) + 1);
        }

        if status == "cancelled" {
            cancelled += 1;
            continue;
        }
        completed += 1;
        revenue += total;
        if let Some(entry) = daily.get_mut(&day) {
            entry["revenue"] = json!(entry["revenue"].as_i64().unwrap_or(0) + total);
        }

        let governorate: String = row
            .try_get("governorate")
            .unwrap_or_else(|_| "غير محدد".to_owned());
        let gov = governorates.entry(governorate).or_default();
        gov.0 += 1;
        gov.1 += total;

        let items: String = row
            .try_get("items_json")
            .unwrap_or_else(|_| "[]".to_owned());
        let parsed_items: Value = serde_json::from_str(&items).unwrap_or_else(|_| json!([]));
        if let Some(items) = parsed_items.as_array() {
            for item in items {
                let Some(object) = item.as_object() else {
                    continue;
                };
                let id = object
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if id.is_empty() {
                    continue;
                }
                let name = object
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_owned();
                let qty = object
                    .get("qty")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .max(0);
                let unit = object
                    .get("unitPrice")
                    .and_then(Value::as_i64)
                    .unwrap_or(0)
                    .max(0);
                let line = object
                    .get("lineTotal")
                    .and_then(Value::as_i64)
                    .unwrap_or_else(|| unit.saturating_mul(qty))
                    .max(0);
                let entry = products.entry(id.to_owned()).or_insert((name, 0, 0));
                entry.1 += qty;
                entry.2 += line;
            }
        }
    }

    let order_count = rows.len() as i64;
    let mut top_products = products.into_iter().map(|(id,(name,quantity,product_revenue))| {
        json!({"id":id,"name":name,"quantity":quantity,"revenue":product_revenue})
    }).collect::<Vec<_>>();
    top_products.sort_by(|a, b| {
        b["quantity"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["quantity"].as_i64().unwrap_or(0))
            .then_with(|| {
                b["revenue"]
                    .as_i64()
                    .unwrap_or(0)
                    .cmp(&a["revenue"].as_i64().unwrap_or(0))
            })
    });
    top_products.truncate(10);

    let mut governorate_rows = governorates.into_iter().map(|(governorate,(orders,gov_revenue))| {
        json!({"governorate":governorate,"orders":orders,"revenue":gov_revenue})
    }).collect::<Vec<_>>();
    governorate_rows.sort_by(|a, b| {
        b["revenue"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["revenue"].as_i64().unwrap_or(0))
    });

    Ok(Json(json!({
        "from":from.to_string(),
        "to":to.to_string(),
        "orders":order_count,
        "cancelled":cancelled,
        "cancellationRate":if order_count > 0 { ((cancelled as f64 / order_count as f64) * 100.0 * 10.0).round() / 10.0 } else { 0.0 },
        "revenue":revenue,
        "averageOrderValue":if completed > 0 { (revenue as f64 / completed as f64).round() as i64 } else { 0 },
        "daily":daily.into_values().collect::<Vec<_>>(),
        "topProducts":top_products,
        "governorates":governorate_rows
    })))
}
