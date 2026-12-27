use std::{env, net::SocketAddr};

use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
};
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use chrono::{Duration, SecondsFormat, Utc};
use ipnet::IpNet;
use pbkdf2::pbkdf2_hmac;
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};
use subtle::ConstantTimeEq;

use crate::{error::AppError, routes::AppState};

const COOKIE_NAME: &str = "saja_customer_session";
const SESSION_DAYS: i64 = 30;
const PASSWORD_ITERATIONS: u32 = 240_000;
const LOGIN_WINDOW_SECONDS: i64 = 300;
const LOGIN_MAX_FAILURES: i64 = 5;

#[derive(Debug, Deserialize)]
pub struct RegisterInput {
    name: String,
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginInput {
    email: String,
    password: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct Customer {
    id: i64,
    name: String,
    email: String,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    ok: bool,
    user: Customer,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    user: Option<Customer>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountOrder {
    id: i64,
    items: serde_json::Value,
    total: i64,
    status: String,
    created_at: String,
}

#[derive(Debug, Serialize)]
pub struct AccountOrdersResponse {
    orders: Vec<AccountOrder>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityEvent {
    event: String,
    ip: String,
    device: String,
    created_at: String,
}

#[derive(Debug, Serialize)]
pub struct SecurityEventsResponse {
    events: Vec<SecurityEvent>,
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<ConnectInfo<SocketAddr>>,
    Json(input): Json<RegisterInput>,
) -> Result<Response, AppError> {
    let name = input.name.trim();
    let email = input.email.trim().to_lowercase();
    if !(3..=80).contains(&name.chars().count()) {
        return Err(AppError::BadRequest("اكتب اسماً صحيحاً (3 إلى 80 حرفاً)."));
    }
    if !valid_email(&email) {
        return Err(AppError::BadRequest("اكتب بريداً إلكترونياً صحيحاً."));
    }
    if !(10..=200).contains(&input.password.len()) {
        return Err(AppError::BadRequest("يجب ألا تقل كلمة المرور عن 10 أحرف."));
    }

    let ip = request_ip(peer, &headers);
    if auth_rate_limited(&state.db, &ip).await? {
        return Err(AppError::TooManyRequests(
            "محاولات كثيرة. انتظر 5 دقائق ثم حاول مجدداً.",
        ));
    }

    let password_hash = hash_customer_password(&input.password);
    let mut tx = state.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO users (name, email, password_hash, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(name)
    .bind(&email)
    .bind(password_hash)
    .bind(utc_now())
    .execute(&mut *tx)
    .await;

    let user_id = match inserted {
        Ok(result) => result.last_insert_rowid(),
        Err(error) if is_unique_violation(&error) => {
            tx.rollback().await?;
            record_auth_event(
                &state.db,
                None,
                "register_failed",
                &ip,
                &user_agent(&headers),
            )
            .await?;
            return Err(AppError::Conflict(
                "هذا البريد مسجّل بالفعل. سجّل الدخول بدلاً من إنشاء حساب جديد.",
            ));
        }
        Err(error) => return Err(AppError::Database(error)),
    };

    let token = new_session_token();
    let expires =
        (Utc::now() + Duration::days(SESSION_DAYS)).to_rfc3339_opts(SecondsFormat::Secs, false);
    sqlx::query(
        "INSERT INTO customer_sessions (token_hash, user_id, created_at, expires_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(token_hash(&token))
    .bind(user_id)
    .bind(utc_now())
    .bind(expires)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    record_auth_event(
        &state.db,
        Some(user_id),
        "register_success",
        &ip,
        &user_agent(&headers),
    )
    .await?;

    let customer = Customer {
        id: user_id,
        name: name.to_owned(),
        email,
    };
    Ok(auth_response(
        axum::http::StatusCode::CREATED,
        customer,
        &token,
        &headers,
    ))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<ConnectInfo<SocketAddr>>,
    Json(input): Json<LoginInput>,
) -> Result<Response, AppError> {
    let email = input.email.trim().to_lowercase();
    let ip = request_ip(peer, &headers);
    if auth_rate_limited(&state.db, &ip).await? {
        return Err(AppError::TooManyRequests(
            "محاولات كثيرة. انتظر 5 دقائق ثم حاول مجدداً.",
        ));
    }

    let user = sqlx::query(
        "SELECT id, name, email, password_hash FROM users WHERE email = ? COLLATE NOCASE",
    )
    .bind(&email)
    .fetch_optional(&state.db)
    .await?;

    let Some(user) = user else {
        record_auth_event(&state.db, None, "login_failed", &ip, &user_agent(&headers)).await?;
        return Err(AppError::Unauthorized(
            "البريد الإلكتروني أو كلمة المرور غير صحيحة.",
        ));
    };

    let stored_hash: String = user.try_get("password_hash")?;
    if !verify_customer_password(&input.password, &stored_hash) {
        let user_id: i64 = user.try_get("id")?;
        record_auth_event(
            &state.db,
            Some(user_id),
            "login_failed",
            &ip,
            &user_agent(&headers),
        )
        .await?;
        return Err(AppError::Unauthorized(
            "البريد الإلكتروني أو كلمة المرور غير صحيحة.",
        ));
    }

    let customer = Customer {
        id: user.try_get("id")?,
        name: user.try_get("name")?,
        email: user.try_get("email")?,
    };
    let token = new_session_token();
    let expires =
        (Utc::now() + Duration::days(SESSION_DAYS)).to_rfc3339_opts(SecondsFormat::Secs, false);
    sqlx::query(
        "INSERT INTO customer_sessions (token_hash, user_id, created_at, expires_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(token_hash(&token))
    .bind(customer.id)
    .bind(utc_now())
    .bind(expires)
    .execute(&state.db)
    .await?;

    record_auth_event(
        &state.db,
        Some(customer.id),
        "login_success",
        &ip,
        &user_agent(&headers),
    )
    .await?;

    Ok(auth_response(
        axum::http::StatusCode::OK,
        customer,
        &token,
        &headers,
    ))
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    peer: Option<ConnectInfo<SocketAddr>>,
) -> Result<Response, AppError> {
    let token = cookie_token(&headers);
    if !token.is_empty() && token.len() <= 128 {
        let hash = token_hash(&token);
        let session = sqlx::query("SELECT user_id FROM customer_sessions WHERE token_hash = ?")
            .bind(&hash)
            .fetch_optional(&state.db)
            .await?;
        sqlx::query("DELETE FROM customer_sessions WHERE token_hash = ?")
            .bind(hash)
            .execute(&state.db)
            .await?;

        if let Some(session) = session {
            let user_id: i64 = session.try_get("user_id")?;
            let ip = request_ip(peer, &headers);
            record_auth_event(
                &state.db,
                Some(user_id),
                "logout",
                &ip,
                &user_agent(&headers),
            )
            .await?;
        }
    }

    let cookie = cookie_header("", 0, &headers);
    let mut response = (
        axum::http::StatusCode::OK,
        Json(serde_json::json!({"ok": true})),
    )
        .into_response();
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    Ok(response)
}

pub async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<MeResponse>, AppError> {
    Ok(Json(MeResponse {
        user: current_customer(&state.db, &headers).await?,
    }))
}

pub async fn account_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AccountOrdersResponse>, AppError> {
    let customer = current_customer(&state.db, &headers)
        .await?
        .ok_or(AppError::Unauthorized("يرجى تسجيل الدخول أولاً."))?;

    let rows = sqlx::query(
        "SELECT id, items_json, total, status, created_at
         FROM orders WHERE user_id = ? ORDER BY id DESC LIMIT 50",
    )
    .bind(customer.id)
    .fetch_all(&state.db)
    .await?;

    let mut orders = Vec::with_capacity(rows.len());
    for row in rows {
        let items_text: String = row.try_get("items_json")?;
        orders.push(AccountOrder {
            id: row.try_get("id")?,
            items: serde_json::from_str(&items_text).unwrap_or_else(|_| serde_json::json!([])),
            total: row.try_get("total")?,
            status: row.try_get("status")?,
            created_at: row.try_get("created_at")?,
        });
    }

    Ok(Json(AccountOrdersResponse { orders }))
}

pub async fn security_events(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<SecurityEventsResponse>, AppError> {
    let customer = current_customer(&state.db, &headers)
        .await?
        .ok_or(AppError::Unauthorized("يرجى تسجيل الدخول أولاً."))?;

    let rows = sqlx::query(
        "SELECT event_type, ip_address, user_agent, created_at
         FROM auth_events WHERE user_id = ?
           AND event_type IN ('login_success', 'login_failed', 'register_success', 'logout')
         ORDER BY id DESC LIMIT 10",
    )
    .bind(customer.id)
    .fetch_all(&state.db)
    .await?;

    let events = rows
        .into_iter()
        .map(|row| {
            let event_type: String = row.try_get("event_type")?;
            Ok(SecurityEvent {
                event: event_label(&event_type).to_owned(),
                ip: row.try_get("ip_address")?,
                device: row.try_get("user_agent")?,
                created_at: row.try_get("created_at")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

    Ok(Json(SecurityEventsResponse { events }))
}

async fn current_customer(
    pool: &SqlitePool,
    headers: &HeaderMap,
) -> Result<Option<Customer>, sqlx::Error> {
    let token = cookie_token(headers);
    if token.is_empty() || token.len() > 128 {
        return Ok(None);
    }

    let row = sqlx::query(
        "SELECT u.id, u.name, u.email
         FROM customer_sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ?",
    )
    .bind(token_hash(&token))
    .bind(utc_now())
    .fetch_optional(pool)
    .await?;

    row.map(|row| {
        Ok(Customer {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            email: row.try_get("email")?,
        })
    })
    .transpose()
}

async fn auth_rate_limited(pool: &SqlitePool, ip: &str) -> Result<bool, sqlx::Error> {
    let cutoff = (Utc::now() - Duration::seconds(LOGIN_WINDOW_SECONDS))
        .to_rfc3339_opts(SecondsFormat::Secs, false);
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM auth_events
         WHERE ip_address = ?
           AND event_type IN ('login_failed', 'register_failed')
           AND created_at >= ?",
    )
    .bind(ip)
    .bind(cutoff)
    .fetch_one(pool)
    .await?;
    Ok(count >= LOGIN_MAX_FAILURES)
}

async fn record_auth_event(
    pool: &SqlitePool,
    user_id: Option<i64>,
    event_type: &str,
    ip: &str,
    agent: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO auth_events (user_id, event_type, ip_address, user_agent, created_at)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(event_type)
    .bind(ip.chars().take(64).collect::<String>())
    .bind(agent.chars().take(300).collect::<String>())
    .bind(utc_now())
    .execute(pool)
    .await?;

    let cutoff = (Utc::now() - Duration::days(180)).to_rfc3339_opts(SecondsFormat::Secs, false);
    sqlx::query("DELETE FROM auth_events WHERE created_at < ?")
        .bind(cutoff)
        .execute(pool)
        .await?;
    Ok(())
}

fn auth_response(
    status: axum::http::StatusCode,
    customer: Customer,
    token: &str,
    headers: &HeaderMap,
) -> Response {
    let cookie = cookie_header(token, SESSION_DAYS * 24 * 60 * 60, headers);
    let mut response = (
        status,
        Json(UserResponse {
            ok: true,
            user: customer,
        }),
    )
        .into_response();
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    response
}

fn cookie_header(token: &str, max_age: i64, headers: &HeaderMap) -> HeaderValue {
    let secure = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("https"))
        || headers
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.to_ascii_lowercase().starts_with("https://"));

    let mut value =
        format!("{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}");
    if secure {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn cookie_token(headers: &HeaderMap) -> String {
    headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .filter_map(|part| {
            let (key, value) = part.trim().split_once('=')?;
            (key == COOKIE_NAME).then(|| value.trim().to_owned())
        })
        .next()
        .unwrap_or_default()
}

fn request_ip(peer: Option<ConnectInfo<SocketAddr>>, headers: &HeaderMap) -> String {
    let Some(peer_ip) = peer.map(|ConnectInfo(address)| address.ip()) else {
        return "unknown".to_owned();
    };

    let trusted = env::var("SAJA_TRUSTED_PROXY_IPS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|value| value.trim().parse::<IpNet>().ok())
        .collect::<Vec<_>>();

    if trusted.iter().any(|network| network.contains(&peer_ip)) {
        let forwarded = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        for candidate in forwarded.split(',').rev() {
            let Ok(candidate_ip) = candidate.trim().parse::<std::net::IpAddr>() else {
                continue;
            };
            if !trusted
                .iter()
                .any(|network| network.contains(&candidate_ip))
            {
                return candidate_ip.to_string();
            }
        }
    }

    peer_ip.to_string()
}

fn user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect()
}

fn new_session_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn token_hash(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex::encode(digest)
}

fn hash_customer_password(password: &str) -> String {
    let mut salt = [0_u8; 16];
    OsRng.fill_bytes(&mut salt);
    let mut digest = [0_u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, PASSWORD_ITERATIONS, &mut digest);
    format!(
        "pbkdf2_sha256${PASSWORD_ITERATIONS}${}${}",
        URL_SAFE.encode(salt),
        URL_SAFE.encode(digest)
    )
}

fn verify_customer_password(password: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    let Some("pbkdf2_sha256") = parts.next() else {
        return false;
    };
    let Some(iterations) = parts.next().and_then(|value| value.parse::<u32>().ok()) else {
        return false;
    };
    if !(100_000..=1_000_000).contains(&iterations) {
        return false;
    }
    let Some(salt) = parts.next().and_then(|value| URL_SAFE.decode(value).ok()) else {
        return false;
    };
    let Some(expected) = parts.next().and_then(|value| URL_SAFE.decode(value).ok()) else {
        return false;
    };
    if parts.next().is_some() || expected.len() != 32 || salt.len() != 16 {
        return false;
    }

    let mut actual = [0_u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut actual);
    actual.as_slice().ct_eq(expected.as_slice()).into()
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

fn is_unique_violation(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|database| database.code())
        .is_some_and(|code| code == "2067" || code == "1555" || code == "23000")
}

fn event_label(event_type: &str) -> &'static str {
    match event_type {
        "login_success" => "تسجيل دخول ناجح",
        "login_failed" => "محاولة دخول فاشلة",
        "register_success" => "إنشاء الحساب",
        "logout" => "تسجيل خروج",
        _ => "نشاط الحساب",
    }
}

fn utc_now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}

#[cfg(test)]
mod tests {
    use super::{hash_customer_password, verify_customer_password};

    #[test]
    fn password_hash_remains_compatible_with_legacy_pbkdf2_format() {
        let hash = hash_customer_password("a-long-customer-password");
        assert!(hash.starts_with("pbkdf2_sha256$240000$"));
        assert!(verify_customer_password("a-long-customer-password", &hash));
        assert!(!verify_customer_password("wrong-password", &hash));
    }
}
