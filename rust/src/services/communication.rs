use axum::{Json, http::StatusCode, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::query;

use crate::{error::AppError, routes::AppState, services::orders::utc_now};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactInput {
    name: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    email: String,
    message: String,
}

#[derive(Debug, Deserialize)]
pub struct NewsletterInput {
    email: String,
}

#[derive(Debug, Serialize)]
pub struct SuccessResponse {
    ok: bool,
    message: &'static str,
}

pub async fn contact(
    State(state): State<AppState>,
    Json(input): Json<ContactInput>,
) -> Result<(StatusCode, Json<SuccessResponse>), AppError> {
    let name = input.name.trim();
    let message = input.message.trim();

    if name.chars().count() < 2 {
        return Err(AppError::BadRequest("اكتب اسمك."));
    }
    if message.chars().count() < 5 {
        return Err(AppError::BadRequest("اكتب رسالتك بوضوح."));
    }

    query(
        "INSERT INTO messages (name, phone, email, message, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(name)
    .bind(super::orders::normalize_phone(&input.phone))
    .bind(input.email.trim())
    .bind(message)
    .bind(utc_now())
    .execute(&state.db)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(SuccessResponse {
            ok: true,
            message: "وصلت رسالتك بنجاح، سنتواصل معك قريباً.",
        }),
    ))
}

pub async fn newsletter(
    State(state): State<AppState>,
    Json(input): Json<NewsletterInput>,
) -> Result<(StatusCode, Json<SuccessResponse>), AppError> {
    let email = input.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(AppError::BadRequest("اكتب بريداً إلكترونياً صحيحاً."));
    }

    query("INSERT OR IGNORE INTO newsletter (email, created_at) VALUES (?, ?)")
        .bind(email)
        .bind(utc_now())
        .execute(&state.db)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(SuccessResponse {
            ok: true,
            message: "تم تسجيل بريدك بنجاح في القائمة الموسمية.",
        }),
    ))
}

fn valid_email(email: &str) -> bool {
    if email.len() > 254 || email.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
}
