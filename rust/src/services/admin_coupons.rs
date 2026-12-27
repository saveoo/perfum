use axum::{
    Extension, Json,
    extract::{Path, State},
};
use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use chrono_tz::Africa::Cairo;
use serde::Deserialize;
use serde_json::Value;
use sqlx::{QueryBuilder, Row, Sqlite};

use crate::{error::AppError, routes::AppState, services::admin::AdminActor};

const INVALID: &str = "بيانات الكوبون غير صالحة.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCoupon {
    code: String,
    percent: i64,
    #[serde(default)]
    usage_limit: i64,
    #[serde(default)]
    expires_at: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCoupon {
    active: Option<bool>,
    percent: Option<i64>,
    usage_limit: Option<i64>,
    expires_at: Option<String>,
}

fn normalize_code(code: &str) -> Result<String, AppError> {
    let code = code.trim().to_ascii_uppercase();
    if !(3..=20).contains(&code.len())
        || !code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(AppError::BadRequest(INVALID));
    }
    Ok(code)
}

fn validate_percent(percent: i64) -> Result<(), AppError> {
    if !(1..=90).contains(&percent) {
        return Err(AppError::BadRequest("نسبة الخصم يجب أن تكون بين 1 و90."));
    }
    Ok(())
}

fn validate_limit(limit: i64) -> Result<(), AppError> {
    if !(0..=1_000_000).contains(&limit) {
        return Err(AppError::BadRequest(
            "حد الاستخدام يجب أن يكون بين صفر ومليون.",
        ));
    }
    Ok(())
}

fn validate_expiry(value: &str) -> Result<(), AppError> {
    let value = value.trim();
    if value.is_empty()
        || DateTime::parse_from_rfc3339(value).is_ok()
        || NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S").is_ok()
        || NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").is_ok()
        || NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok()
    {
        Ok(())
    } else {
        Err(AppError::BadRequest("تاريخ الانتهاء غير صالح."))
    }
}

pub async fn list(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT c.code,c.percent,c.active,c.created_at,c.expires_at,c.usage_limit,
         (SELECT COUNT(*) FROM orders o WHERE o.discount_code=c.code AND o.status!='cancelled') AS used_count
         FROM coupons c ORDER BY c.created_at DESC,c.code ASC"
    ).fetch_all(&state.db).await?;
    let coupons = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "code": row.try_get::<String,_>("code").unwrap_or_default(),
                "percent": row.try_get::<i64,_>("percent").unwrap_or_default(),
                "active": row.try_get::<i64,_>("active").unwrap_or_default() != 0,
                "createdAt": row.try_get::<String,_>("created_at").unwrap_or_default(),
                "expiresAt": row.try_get::<String,_>("expires_at").unwrap_or_default(),
                "usageLimit": row.try_get::<i64,_>("usage_limit").unwrap_or_default(),
                "usedCount": row.try_get::<i64,_>("used_count").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"coupons":coupons})))
}

pub async fn create(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Json(input): Json<CreateCoupon>,
) -> Result<(axum::http::StatusCode, Json<Value>), AppError> {
    let code = normalize_code(&input.code)?;
    validate_percent(input.percent)?;
    validate_limit(input.usage_limit)?;
    validate_expiry(&input.expires_at)?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO coupons(code,percent,active,created_at,expires_at,usage_limit)
         VALUES(?,?,1,?,?,?)
         ON CONFLICT(code) DO UPDATE SET percent=excluded.percent,active=1,
         expires_at=excluded.expires_at,usage_limit=excluded.usage_limit",
    )
    .bind(&code)
    .bind(input.percent)
    .bind(&now)
    .bind(input.expires_at.trim())
    .bind(input.usage_limit)
    .execute(&mut *tx)
    .await?;
    audit(&mut tx, &actor, "coupon_created_or_replaced", &code, &now).await?;
    tx.commit().await?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(serde_json::json!({
            "ok":true,"code":code,"percent":input.percent
        })),
    ))
}

pub async fn update(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(raw_code): Path<String>,
    Json(input): Json<UpdateCoupon>,
) -> Result<Json<Value>, AppError> {
    let code = normalize_code(&raw_code)?;
    if let Some(percent) = input.percent {
        validate_percent(percent)?;
    }
    if let Some(limit) = input.usage_limit {
        validate_limit(limit)?;
    }
    if let Some(ref expiry) = input.expires_at {
        validate_expiry(expiry)?;
    }

    let mut builder = QueryBuilder::<Sqlite>::new("UPDATE coupons SET ");
    let mut separated = builder.separated(", ");
    let mut count = 0usize;
    if let Some(active) = input.active {
        separated
            .push("active = ")
            .push_bind_unseparated(i64::from(active));
        count += 1;
    }
    if let Some(percent) = input.percent {
        separated.push("percent = ").push_bind_unseparated(percent);
        count += 1;
    }
    if let Some(limit) = input.usage_limit {
        separated
            .push("usage_limit = ")
            .push_bind_unseparated(limit);
        count += 1;
    }
    if let Some(expiry) = input.expires_at {
        separated
            .push("expires_at = ")
            .push_bind_unseparated(expiry.trim().to_owned());
        count += 1;
    }
    if count == 0 {
        return Err(AppError::BadRequest("لا توجد بيانات للتحديث."));
    }
    builder.push(" WHERE code = ").push_bind(&code);
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut tx = state.db.begin().await?;
    let result = builder.build().execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("الكوبون غير موجود."));
    }
    audit(&mut tx, &actor, "coupon_updated", &code, &now).await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true})))
}

pub async fn delete(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(raw_code): Path<String>,
) -> Result<Json<Value>, AppError> {
    let code = normalize_code(&raw_code)?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut tx = state.db.begin().await?;
    let result = sqlx::query("DELETE FROM coupons WHERE code=?")
        .bind(&code)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("الكوبون غير موجود."));
    }
    audit(&mut tx, &actor, "coupon_deleted", &code, &now).await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true})))
}

async fn audit(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    actor: &AdminActor,
    action: &str,
    target: &str,
    now: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at)
         VALUES(?,?,?,?,?,?)",
    )
    .bind(actor.user_id)
    .bind(&actor.name)
    .bind(&actor.role)
    .bind(action)
    .bind(target)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
