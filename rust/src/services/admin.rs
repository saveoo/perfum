use std::{collections::HashSet, env, net::SocketAddr};

use axum::{
    Json,
    extract::{ConnectInfo, Extension, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE};
use chrono::{Duration, SecondsFormat, Utc};
use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use pbkdf2::pbkdf2_hmac;
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::Sha256;
use sqlx::Row;
use subtle::ConstantTimeEq;

use crate::{error::AppError, routes::AppState};
type HmacSha1 = Hmac<Sha1>;
const SESSION_HOURS: i64 = 12;

#[derive(Clone, Debug)]
pub struct AdminActor {
    pub user_id: Option<i64>,
    pub name: String,
    pub role: String,
}

#[derive(Deserialize)]
pub struct LoginInput {
    #[serde(default)]
    username: String,
    password: String,
    #[serde(default)]
    otp: String,
}
#[derive(Deserialize)]
pub struct TotpCode {
    code: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    token: String,
    expires_at: String,
    actor: ActorResponse,
}
#[derive(Serialize)]
struct ActorResponse {
    name: String,
    role: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    authenticated: bool,
    actor: ActorResponse,
    permissions: Vec<&'static str>,
}

pub async fn guard(
    State(state): State<AppState>,
    mut request: axum::extract::Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_owned();
    let method = request.method().clone();
    let Some(token) = bearer(request.headers()) else {
        return AppError::Unauthorized("يرجى تسجيل الدخول إلى لوحة الإدارة.").into_response();
    };
    if token.len() > 128 {
        return AppError::Unauthorized("جلسة الإدارة غير صالحة.").into_response();
    }
    let session = sqlx::query(
        "SELECT actor_user_id,actor_name,actor_role FROM admin_sessions WHERE token=? AND expires_at>?",
    ).bind(token).bind(now()).fetch_optional(&state.db).await;
    let Ok(Some(session)) = session else {
        return AppError::Unauthorized("انتهت جلسة الإدارة أو لم تعد صالحة.").into_response();
    };
    let actor = match (|| {
        Ok::<_, sqlx::Error>(AdminActor {
            user_id: session.try_get("actor_user_id")?,
            name: session.try_get("actor_name")?,
            role: session.try_get("actor_role")?,
        })
    })() {
        Ok(actor) => actor,
        Err(_) => return AppError::Unauthorized("جلسة الإدارة غير صالحة.").into_response(),
    };
    let public_admin_session_route = path == "/api/admin/me" || path == "/api/admin/logout";
    if !public_admin_session_route && !allows(&actor.role, permission_for(&path, &method)) {
        return AppError::Forbidden("ليست لديك صلاحية لتنفيذ هذا الإجراء.").into_response();
    }
    request.extensions_mut().insert(actor);
    next.run(request).await
}

pub async fn login(
    State(state): State<AppState>,
    peer: ConnectInfo<SocketAddr>,
    Json(input): Json<LoginInput>,
) -> Result<Json<LoginResponse>, AppError> {
    if input.password.is_empty() || input.password.len() > 200 {
        return Err(AppError::Unauthorized("بيانات الدخول غير صحيحة."));
    }
    let ip = peer.0.ip().to_string();
    if admin_login_rate_limited(&state.db, &ip).await? {
        return Err(AppError::TooManyRequests(
            "محاولات دخول كثيرة. انتظر خمس دقائق ثم حاول مجدداً.",
        ));
    }
    let actor = if input.username.trim().is_empty() {
        let configured = env::var("ADMIN_PASSWORD")
            .ok()
            .filter(|value| !value.is_empty())
            .or_else(|| env::var("SAJA_ADMIN_PASS").ok())
            .unwrap_or_default();
        if configured.is_empty() {
            return Err(AppError::NotFound("تسجيل دخول الإدارة غير مهيأ على الخادم."));
        }
        if !constant_time_equal(input.password.as_bytes(), configured.as_bytes()) {
            record_admin_login_failure(&state.db, &ip).await?;
            return Err(AppError::Unauthorized("كلمة المرور غير صحيحة."));
        }
        let row = sqlx::query("SELECT secret,enabled FROM admin_totp_settings WHERE id=1")
            .fetch_optional(&state.db)
            .await?;
        if let Some(row) = row {
            let enabled: i64 = row.try_get("enabled")?;
            let secret: String = row.try_get("secret")?;
            if enabled == 1 && !verify_totp(&secret, &input.otp) {
                return Err(AppError::Unauthorized("أدخل رمز التحقق المكوّن من 6 أرقام."));
            }
        }
        AdminActor {
            user_id: None,
            name: "مالك المتجر".into(),
            role: "owner".into(),
        }
    } else {
        let username = input.username.trim().to_lowercase();
        let row = sqlx::query(
            "SELECT id,display_name,password_hash,role,totp_secret,totp_enabled              FROM admin_users WHERE username=? COLLATE NOCASE AND active=1",
        ).bind(username).fetch_optional(&state.db).await?;
        let Some(row) = row else {
            record_admin_login_failure(&state.db, &ip).await?;
            return Err(AppError::Unauthorized("بيانات الدخول غير صحيحة."));
        };
        let hash: String = row.try_get("password_hash")?;
        let secret: String = row.try_get("totp_secret")?;
        let enabled: i64 = row.try_get("totp_enabled")?;
        if !verify_password(&input.password, &hash)
            || secret.is_empty()
            || !verify_totp(&secret, &input.otp)
        {
            record_admin_login_failure(&state.db, &ip).await?;
            return Err(AppError::Unauthorized(
                "بيانات الدخول أو رمز التحقق غير صحيح.",
            ));
        }
        if enabled != 1 {
            sqlx::query("UPDATE admin_users SET totp_enabled=1,updated_at=? WHERE id=?")
                .bind(now())
                .bind(row.try_get::<i64, _>("id")?)
                .execute(&state.db)
                .await?;
        }
        AdminActor {
            user_id: Some(row.try_get("id")?),
            name: row.try_get("display_name")?,
            role: row.try_get("role")?,
        }
    };

    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token = URL_SAFE.encode(bytes);
    let expires =
        (Utc::now() + Duration::hours(SESSION_HOURS)).to_rfc3339_opts(SecondsFormat::Secs, false);
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_user_id,actor_name,actor_role)          VALUES(?,?,?,?,?,?)",
    ).bind(&token).bind(now()).bind(&expires).bind(actor.user_id)
     .bind(&actor.name).bind(&actor.role).execute(&state.db).await?;
    audit(&state.db, &actor, "admin_login", "").await?;
    Ok(Json(LoginResponse {
        token,
        expires_at: expires,
        actor: ActorResponse {
            name: actor.name,
            role: actor.role,
        },
    }))
}

pub async fn me(Extension(actor): Extension<AdminActor>) -> Result<Json<MeResponse>, AppError> {
    let permissions = role_permissions(&actor.role);
    Ok(Json(MeResponse {
        authenticated: true,
        actor: ActorResponse {
            name: actor.name.clone(),
            role: actor.role.clone(),
        },
        permissions,
    }))
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Extension(actor): Extension<AdminActor>,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = bearer(&headers).unwrap_or_default();
    if !token.is_empty() {
        sqlx::query("DELETE FROM admin_sessions WHERE token=?")
            .bind(token)
            .execute(&state.db)
            .await?;
        audit(&state.db, &actor, "admin_logout", "").await?;
    }
    Ok(Json(serde_json::json!({"ok":true})))
}

pub async fn totp_setup(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
) -> Result<Json<serde_json::Value>, AppError> {
    if actor.role != "owner" {
        return Err(AppError::Forbidden("هذا الإجراء متاح لمالك المتجر فقط."));
    }
    let mut bytes = [0_u8; 20];
    OsRng.fill_bytes(&mut bytes);
    let secret = BASE32_NOPAD.encode(&bytes);
    sqlx::query(
        "INSERT INTO admin_totp_settings(id,secret,enabled,updated_at) VALUES(1,?,0,?)          ON CONFLICT(id) DO UPDATE SET secret=excluded.secret,enabled=0,updated_at=excluded.updated_at",
    ).bind(&secret).bind(now()).execute(&state.db).await?;
    audit(&state.db, &actor, "owner_totp_setup_started", "").await?;
    let uri = format!(
        "otpauth://totp/Saja%20Perfumes:owner?secret={secret}&issuer=Saja%20Perfumes&algorithm=SHA1&digits=6&period=30"
    );
    Ok(Json(serde_json::json!({"secret":secret,"otpauthUri":uri,
        "instruction":"أضف الحساب إلى تطبيق المصادقة ثم أدخل الرمز الحالي لتفعيل التحقق بخطوتين."})))
}

pub async fn totp_verify(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Json(input): Json<TotpCode>,
) -> Result<Json<serde_json::Value>, AppError> {
    if actor.role != "owner" {
        return Err(AppError::Forbidden("هذا الإجراء متاح لمالك المتجر فقط."));
    }
    let row = sqlx::query("SELECT secret FROM admin_totp_settings WHERE id=1")
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::BadRequest("ابدأ إعداد التحقق بخطوتين أولاً."))?;
    let secret: String = row.try_get("secret")?;
    if !verify_totp(&secret, &input.code) {
        return Err(AppError::BadRequest("رمز التحقق غير صحيح."));
    }
    sqlx::query("UPDATE admin_totp_settings SET enabled=1,updated_at=? WHERE id=1")
        .bind(now())
        .execute(&state.db)
        .await?;
    audit(&state.db, &actor, "owner_totp_enabled", "").await?;
    Ok(Json(serde_json::json!({"ok":true,"enabled":true})))
}

pub async fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({"error":"المسار الإداري غير موجود."})),
    )
        .into_response()
}

async fn admin_login_rate_limited(pool: &sqlx::SqlitePool, ip: &str) -> Result<bool, sqlx::Error> {
    let cutoff = (Utc::now() - Duration::minutes(5)).to_rfc3339_opts(SecondsFormat::Secs, false);
    let failures: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM auth_events
         WHERE event_type='admin_login_failed' AND ip_address=? AND created_at>=?",
    )
    .bind(ip)
    .bind(cutoff)
    .fetch_one(pool)
    .await?;
    Ok(failures >= 5)
}

async fn record_admin_login_failure(pool: &sqlx::SqlitePool, ip: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO auth_events(user_id,event_type,ip_address,user_agent,created_at)
         VALUES(NULL,'admin_login_failed',?,'Rust admin login',?)",
    )
    .bind(ip.chars().take(64).collect::<String>())
    .bind(now())
    .execute(pool)
    .await?;
    Ok(())
}

async fn audit(
    pool: &sqlx::SqlitePool,
    actor: &AdminActor,
    action: &str,
    target: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at) VALUES(?,?,?,?,?,?)",
    ).bind(actor.user_id).bind(&actor.name).bind(&actor.role).bind(action).bind(target)
     .bind(now()).execute(pool).await?;
    Ok(())
}

fn permission_for(path: &str, method: &axum::http::Method) -> Option<&'static str> {
    if path.starts_with("/api/admin/staff")
        || path.starts_with("/api/admin/audit-log")
        || path.starts_with("/api/admin/2fa")
    {
        return Some("owner.only");
    }
    if path.starts_with("/api/admin/customers") {
        return Some("customers.read");
    }
    if path.starts_with("/api/admin/orders") {
        return Some(if method == axum::http::Method::GET {
            "orders.read"
        } else {
            "orders.write"
        });
    }
    if path.starts_with("/api/admin/reports") || path.starts_with("/api/admin/analytics") {
        return Some("reports.read");
    }
    if path == "/api/admin/summary" {
        return Some("dashboard.read");
    }
    if path.starts_with("/api/admin/products") || path.starts_with("/api/admin/upload") {
        return Some(if method == axum::http::Method::GET {
            "catalog.read"
        } else {
            "catalog.write"
        });
    }
    if path.starts_with("/api/admin/coupons") {
        return Some("coupons.write");
    }
    if path.starts_with("/api/admin/messages")
        || path.starts_with("/api/admin/newsletter")
        || path.starts_with("/api/admin/reviews")
    {
        return Some(if method == axum::http::Method::GET {
            "support.read"
        } else {
            "support.write"
        });
    }
    if path.starts_with("/api/admin/auth-events") {
        return Some("security.read");
    }
    if path.starts_with("/api/admin/settings") {
        return Some("settings.write");
    }
    None
}

fn allows(role: &str, permission: Option<&str>) -> bool {
    if role == "owner" {
        return true;
    }
    let granted: HashSet<&str> = match role {
        "manager" => [
            "dashboard.read",
            "orders.read",
            "orders.write",
            "customers.read",
            "reports.read",
            "catalog.read",
            "catalog.write",
            "coupons.write",
            "support.read",
            "support.write",
            "settings.write",
            "security.read",
        ]
        .into_iter()
        .collect(),
        "orders" => [
            "dashboard.read",
            "orders.read",
            "orders.write",
            "customers.read",
        ]
        .into_iter()
        .collect(),
        "catalog" => ["dashboard.read", "catalog.read", "catalog.write"]
            .into_iter()
            .collect(),
        "support" => ["dashboard.read", "support.read", "support.write"]
            .into_iter()
            .collect(),
        "analyst" => [
            "dashboard.read",
            "orders.read",
            "customers.read",
            "reports.read",
        ]
        .into_iter()
        .collect(),
        _ => HashSet::new(),
    };
    permission.is_some_and(|p| granted.contains(p))
}

fn role_permissions(role: &str) -> Vec<&'static str> {
    match role {
        "owner" => vec![
            "dashboard.read",
            "orders.read",
            "orders.write",
            "customers.read",
            "reports.read",
            "catalog.read",
            "catalog.write",
            "coupons.write",
            "support.read",
            "support.write",
            "settings.write",
            "security.read",
            "owner.only",
        ],
        "manager" => vec![
            "dashboard.read",
            "orders.read",
            "orders.write",
            "customers.read",
            "reports.read",
            "catalog.read",
            "catalog.write",
            "coupons.write",
            "support.read",
            "support.write",
            "settings.write",
            "security.read",
        ],
        "orders" => vec![
            "dashboard.read",
            "orders.read",
            "orders.write",
            "customers.read",
        ],
        "catalog" => vec!["dashboard.read", "catalog.read", "catalog.write"],
        "support" => vec!["dashboard.read", "support.read", "support.write"],
        "analyst" => vec![
            "dashboard.read",
            "orders.read",
            "customers.read",
            "reports.read",
        ],
        _ => vec![],
    }
}

fn bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}
fn verify_password(password: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    if parts.next() != Some("pbkdf2_sha256") {
        return false;
    }
    let Some(iterations) = parts.next().and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    if !(100_000..=1_000_000).contains(&iterations) {
        return false;
    }
    let Some(salt) = parts.next().and_then(|s| URL_SAFE.decode(s).ok()) else {
        return false;
    };
    let Some(expected) = parts.next().and_then(|s| URL_SAFE.decode(s).ok()) else {
        return false;
    };
    if parts.next().is_some() || salt.len() != 16 || expected.len() != 32 {
        return false;
    }
    let mut actual = [0_u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut actual);
    bool::from(actual.as_slice().ct_eq(expected.as_slice()))
}
fn verify_totp(secret: &str, code: &str) -> bool {
    let normalized = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    if normalized.len() != 6 || !normalized.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let Ok(key) = BASE32_NOPAD.decode(secret.to_ascii_uppercase().as_bytes()) else {
        return false;
    };
    let counter = Utc::now().timestamp().div_euclid(30) as u64;
    for offset in [-1_i64, 0, 1] {
        let step = (counter as i64 + offset) as u64;
        let Ok(mut mac) = HmacSha1::new_from_slice(&key) else {
            return false;
        };
        mac.update(&step.to_be_bytes());
        let digest = mac.finalize().into_bytes();
        let index = (digest[19] & 0x0f) as usize;
        let binary = (u32::from(digest[index] & 0x7f) << 24)
            | (u32::from(digest[index + 1]) << 16)
            | (u32::from(digest[index + 2]) << 8)
            | u32::from(digest[index + 3]);
        let expected = format!("{:06}", binary % 1_000_000);
        if constant_time_equal(expected.as_bytes(), normalized.as_bytes()) {
            return true;
        }
    }
    false
}
fn constant_time_equal(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && bool::from(a.ct_eq(b))
}
fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

#[cfg(test)]
mod permission_tests {
    use super::{allows, role_permissions};

    #[test]
    fn employee_roles_are_restricted_to_their_permission_sets() {
        assert!(allows("orders", Some("orders.read")));
        assert!(allows("orders", Some("orders.write")));
        assert!(!allows("orders", Some("catalog.write")));
        assert!(!allows("orders", Some("support.read")));
        assert!(!allows("orders", Some("owner.only")));

        assert!(allows("catalog", Some("catalog.write")));
        assert!(!allows("catalog", Some("orders.write")));
        assert!(!allows("catalog", Some("customers.read")));

        assert!(allows("support", Some("support.read")));
        assert!(allows("support", Some("support.write")));
        assert!(!allows("support", Some("reports.read")));
        assert!(!allows("support", Some("owner.only")));

        assert!(allows("analyst", Some("reports.read")));
        assert!(!allows("analyst", Some("catalog.write")));
        assert!(!allows("analyst", Some("support.write")));
    }

    #[test]
    fn only_owner_has_owner_only_permission() {
        for role in [
            "manager", "orders", "catalog", "support", "analyst", "unknown",
        ] {
            assert!(!allows(role, Some("owner.only")));
            assert!(!role_permissions(role).contains(&"owner.only"));
        }
        assert!(allows("owner", Some("owner.only")));
        assert!(role_permissions("owner").contains(&"owner.only"));
    }
}
