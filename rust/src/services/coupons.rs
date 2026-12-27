use crate::{error::AppError, routes::AppState};
use axum::{Json, extract::State};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Africa::Cairo;
use serde::{Deserialize, Serialize};
use sqlx::Row;
#[derive(Deserialize)]
pub struct ValidateInput {
    code: String,
}
#[derive(Serialize)]
pub struct ValidateResponse {
    code: String,
    percent: i64,
}
pub async fn validate(
    State(state): State<AppState>,
    Json(input): Json<ValidateInput>,
) -> Result<Json<ValidateResponse>, AppError> {
    let code = input.code.trim().to_uppercase();
    if !(3..=20).contains(&code.len())
        || !code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(AppError::NotFound(
            "كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام.",
        ));
    }
    let row = sqlx::query(
        "SELECT code,percent,active,expires_at,usage_limit FROM coupons WHERE code=? AND active=1",
    )
    .bind(&code)
    .fetch_optional(&state.db)
    .await?;
    let Some(row) = row else {
        return Err(AppError::NotFound(
            "كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام.",
        ));
    };
    let used: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE discount_code=? AND status!='cancelled'",
    )
    .bind(&code)
    .fetch_one(&state.db)
    .await?;
    let percent: i64 = row.try_get("percent")?;
    let expires: String = row.try_get("expires_at")?;
    let limit: i64 = row.try_get("usage_limit")?;
    let expired = is_expired(&expires);
    if !(1..=90).contains(&percent) || expired || (limit > 0 && used >= limit) {
        return Err(AppError::NotFound(
            "كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام.",
        ));
    }
    Ok(Json(ValidateResponse {
        code: row.try_get("code")?,
        percent,
    }))
}


pub fn is_expired(expires: &str) -> bool {
    let value = expires.trim();
    if value.is_empty() {
        return false;
    }
    if let Ok(date) = DateTime::parse_from_rfc3339(value) {
        return date <= Utc::now();
    }
    let local_now = Utc::now().with_timezone(&Cairo);
    if let Ok(date_time) = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S") {
        return local_now.naive_local() >= date_time;
    }
    if let Ok(date_time) = NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S") {
        return local_now.naive_local() >= date_time;
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return date < local_now.date_naive();
    }
    true
}
