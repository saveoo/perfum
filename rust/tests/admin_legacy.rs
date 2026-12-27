use axum::{
    body::Body,
    http::{Method, Request},
};
use http_body_util::BodyExt;
use saja_perfumes::{routes, routes::AppState};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use tower::ServiceExt;

async fn pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    for sql in [
        "CREATE TABLE admin_sessions(token TEXT PRIMARY KEY,created_at TEXT,expires_at TEXT,actor_user_id INTEGER,actor_name TEXT,actor_role TEXT)",
        "CREATE TABLE admin_users(id INTEGER PRIMARY KEY,username TEXT,display_name TEXT,password_hash TEXT,role TEXT,totp_secret TEXT,totp_enabled INTEGER,active INTEGER,created_at TEXT,updated_at TEXT)",
        "CREATE TABLE users(id INTEGER PRIMARY KEY,name TEXT)",
        "CREATE TABLE auth_events(id INTEGER PRIMARY KEY,user_id INTEGER,event_type TEXT,ip_address TEXT,user_agent TEXT,created_at TEXT)",
        "CREATE TABLE admin_audit_log(id INTEGER PRIMARY KEY,actor_user_id INTEGER,actor_name TEXT,actor_role TEXT,action TEXT,target TEXT,created_at TEXT)",
        "CREATE TABLE reviews(id INTEGER PRIMARY KEY,product_id TEXT,author TEXT,rating INTEGER,comment TEXT,created_at TEXT)",
        "CREATE TABLE products(id TEXT PRIMARY KEY,name TEXT)",
        "CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL)",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    sqlx::query("INSERT INTO admin_sessions VALUES('owner-token','2026-01-01','2099-01-01',NULL,'Owner','owner')")
        .execute(&pool).await.unwrap();
    pool
}

fn app(pool: SqlitePool) -> axum::Router {
    routes::router(
        AppState { db: pool },
        std::path::Path::new("missing-static"),
    )
}

async fn body(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn admin_request(method: Method, uri: &str, payload: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", "Bearer owner-token");
    if payload.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    builder
        .body(
            payload
                .map(str::to_owned)
                .map(Body::from)
                .unwrap_or_else(Body::empty),
        )
        .unwrap()
}

#[tokio::test]
async fn admin_legacy_reads_return_compatible_envelopes() {
    let pool = pool().await;
    sqlx::query("INSERT INTO users VALUES(7,'عميل')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO auth_events VALUES(1,7,'login_success','127.0.0.1','Browser','2026-12-27')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_audit_log VALUES(1,NULL,'Owner','owner','login','', '2026-12-27')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO products VALUES('oud','العود')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO reviews VALUES(2,'oud','مراجع',5,'رائع','2026-12-27')")
        .execute(&pool)
        .await
        .unwrap();

    let response = app(pool)
        .oneshot(admin_request(Method::GET, "/api/admin/auth-events", None))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(body(response).await["events"][0]["user"], "عميل");
}

#[tokio::test]
async fn admin_review_delete_is_audited_and_settings_update_is_atomic() {
    let pool = pool().await;
    sqlx::query("INSERT INTO reviews VALUES(9,'oud','مراجع',4,'جيد','2026-12-27')")
        .execute(&pool)
        .await
        .unwrap();
    let response = app(pool.clone())
        .oneshot(admin_request(Method::DELETE, "/api/admin/reviews/9", None))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reviews WHERE id=9")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
    let audit: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM admin_audit_log WHERE action='review_deleted'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(audit, 1);

    let response = app(pool.clone())
        .oneshot(admin_request(
            Method::PATCH,
            "/api/admin/settings",
            Some(r#"{"shipping_fee":75,"hero_title":"عنوان جديد","unknown":"ignored"}"#),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let fee: String = sqlx::query_scalar("SELECT value FROM settings WHERE key='shipping_fee'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(fee, "75");
    let title: String = sqlx::query_scalar("SELECT value FROM settings WHERE key='hero_title'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(title, "عنوان جديد");
    let audit: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM admin_audit_log WHERE action='store_settings_updated'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
}

#[tokio::test]
async fn owner_only_audit_log_rejects_non_owner_roles() {
    let pool = pool().await;
    sqlx::query("UPDATE admin_sessions SET actor_role='orders'")
        .execute(&pool)
        .await
        .unwrap();
    let response = app(pool)
        .oneshot(admin_request(Method::GET, "/api/admin/audit-log", None))
        .await
        .unwrap();
    assert_eq!(response.status(), 403);
}

#[tokio::test]
async fn owner_staff_directory_never_exposes_credentials_or_totp_secrets() {
    let pool = pool().await;
    sqlx::query("INSERT INTO admin_users VALUES(3,'worker','موظف','HASH_MUST_NOT_LEAK','orders','SECRET_MUST_NOT_LEAK',1,1,'2026-12-27','2026-12-27')")
        .execute(&pool).await.unwrap();
    let response = app(pool)
        .oneshot(admin_request(Method::GET, "/api/admin/staff", None))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let json = body(response).await;
    assert_eq!(json["staff"][0]["username"], "worker");
    assert_eq!(json["staff"][0]["roleLabel"], "الطلبات");
    assert_eq!(json["staff"][0]["twoFactorEnabled"], true);
    assert!(json["staff"][0].get("password_hash").is_none());
    assert!(json["staff"][0].get("totp_secret").is_none());
    assert!(
        json["roles"]
            .as_array()
            .unwrap()
            .iter()
            .all(|role| role["id"] != "owner")
    );
}

#[tokio::test]
async fn staff_directory_is_owner_only() {
    let pool = pool().await;
    sqlx::query("UPDATE admin_sessions SET actor_role='manager'")
        .execute(&pool)
        .await
        .unwrap();
    let response = app(pool)
        .oneshot(admin_request(Method::GET, "/api/admin/staff", None))
        .await
        .unwrap();
    assert_eq!(response.status(), 403);
}
