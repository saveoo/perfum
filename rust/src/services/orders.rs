use axum::{
    Json,
    extract::{Query, State},
};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{error::AppError, routes::AppState};

#[derive(Debug, Deserialize)]
pub struct TrackQuery {
    id: String,
    phone: String,
}

#[derive(Debug, Serialize)]
pub struct TrackResponse {
    order: TrackedOrder,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedOrder {
    id: i64,
    name: String,
    governorate: String,
    items: serde_json::Value,
    subtotal: i64,
    discount_amount: i64,
    shipping_fee: i64,
    total: i64,
    status: String,
    created_at: String,
}

pub async fn track(
    State(state): State<AppState>,
    Query(query): Query<TrackQuery>,
) -> Result<Json<TrackResponse>, AppError> {
    let order_id = query
        .id
        .trim()
        .trim_start_matches('#')
        .parse::<i64>()
        .map_err(|_| AppError::BadRequest("أدخل رقم طلب صحيح."))?;
    let phone = normalize_phone(&query.phone);

    if !is_egyptian_mobile(&phone) {
        return Err(AppError::BadRequest(
            "أدخل رقم الموبايل المستخدم في الطلب.",
        ));
    }

    let row = sqlx::query(
        "SELECT id, customer_name, governorate, items_json, subtotal, discount_amount,
                shipping_fee, total, status, created_at
         FROM orders WHERE id = ? AND phone = ?",
    )
    .bind(order_id)
    .bind(phone)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound("لم نجد طلباً مطابقاً لهذا الرقم والموبايل."))?;

    let items_text: String = row.try_get("items_json")?;
    let items = serde_json::from_str(&items_text).unwrap_or_else(|_| serde_json::json!([]));

    Ok(Json(TrackResponse {
        order: TrackedOrder {
            id: row.try_get("id")?,
            name: row.try_get("customer_name")?,
            governorate: row.try_get("governorate")?,
            items,
            subtotal: row.try_get("subtotal")?,
            discount_amount: row.try_get("discount_amount").unwrap_or(0),
            shipping_fee: row.try_get("shipping_fee")?,
            total: row.try_get("total")?,
            status: row.try_get("status")?,
            created_at: row.try_get("created_at")?,
        },
    }))
}

pub fn normalize_phone(input: &str) -> String {
    input
        .chars()
        .filter_map(|ch| {
            let code = ch as u32;
            if (0x0660..=0x0669).contains(&code) {
                char::from_u32(code - 0x0660 + u32::from(b'0'))
            } else if (0x06f0..=0x06f9).contains(&code) {
                char::from_u32(code - 0x06f0 + u32::from(b'0'))
            } else if ch == ' ' || ch == '-' {
                None
            } else {
                Some(ch)
            }
        })
        .collect()
}

pub fn is_egyptian_mobile(phone: &str) -> bool {
    let bytes = phone.as_bytes();
    bytes.len() == 11
        && bytes.starts_with(b"01")
        && matches!(bytes[2], b'0' | b'1' | b'2' | b'5')
        && bytes.iter().all(u8::is_ascii_digit)
}

pub fn utc_now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}
