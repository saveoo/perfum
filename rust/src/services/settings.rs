use std::collections::HashMap;

use axum::{Json, extract::State};
use serde::Serialize;

use crate::{error::AppError, routes::AppState};

#[derive(Serialize)]
pub struct SettingsResponse {
    settings: HashMap<String, String>,
}

pub async fn get_public(
    State(state): State<AppState>,
) -> Result<Json<SettingsResponse>, AppError> {
    let mut settings = default_settings();
    let rows = sqlx::query("SELECT key, value FROM settings")
        .fetch_all(&state.db)
        .await?;

    use sqlx::Row;
    for row in rows {
        let key: String = row.try_get("key")?;
        let value: String = row.try_get("value")?;
        if settings.contains_key(&key) {
            settings.insert(key, value);
        }
    }

    Ok(Json(SettingsResponse { settings }))
}

fn default_settings() -> HashMap<String, String> {
    HashMap::from([
        ("brand_name".to_owned(), "سَجَى".to_owned()),
        ("brand_sub".to_owned(), "دار عطور".to_owned()),
        ("announcement".to_owned(), String::new()),
        ("hero_note".to_owned(), "إصدار موسم 2026".to_owned()),
        (
            "hero_title".to_owned(),
            "عطورٌ تُروى بهدوء وتبقى طويلاً".to_owned(),
        ),
        (
            "hero_desc".to_owned(),
            "تركيبات نيش مُعتّقة بتركيز Parfum 28%، تمزج بين دفء العود المدخّن، صفاء الحمضيات، وأناقة الزهور البيضاء في زجاج ثقيل مصمم ليبقى.".to_owned(),
        ),
        ("hero_image".to_owned(), "images/hero-oud.jpg".to_owned()),
        ("free_shipping_threshold".to_owned(), "800".to_owned()),
        ("shipping_fee".to_owned(), "60".to_owned()),
        ("whatsapp".to_owned(), String::new()),
        ("email".to_owned(), String::new()),
        (
            "footer_tagline".to_owned(),
            "دار عطور نيش معاصرة — القاهرة، مصر.".to_owned(),
        ),
    ])
}
