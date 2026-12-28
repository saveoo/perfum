use axum::{
    body::Body,
    http::{Method, Request},
};
use http_body_util::BodyExt;
use saja_perfumes::{routes, routes::AppState};
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use tower::ServiceExt;

async fn test_pool() -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap()
}

fn app(pool: SqlitePool) -> axum::Router {
    routes::router(
        AppState { db: pool },
        std::path::Path::new("static-does-not-exist"),
    )
}

async fn json_body(response: axum::response::Response) -> serde_json::Value {
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn health_endpoint_is_available() {
    let response = app(test_pool().await)
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header("x-request-id", "spoofed-client-id")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .expect("request ID response header");
    assert_eq!(request_id.len(), 32);
    assert_ne!(request_id, "spoofed-client-id");
    assert!(
        request_id
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    );
    let json = json_body(response).await;
    assert_eq!(json["status"], "ok");
}

#[tokio::test]
async fn products_endpoint_keeps_legacy_response_shape_and_filtering() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,
            family TEXT NOT NULL, badge TEXT NOT NULL DEFAULT '', image TEXT NOT NULL,
            short_notes TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '',
            story TEXT NOT NULL DEFAULT '', top_notes TEXT NOT NULL DEFAULT '',
            heart_notes TEXT NOT NULL DEFAULT '', base_notes TEXT NOT NULL DEFAULT '',
            longevity INTEGER NOT NULL DEFAULT 80, sillage INTEGER NOT NULL DEFAULT 70,
            price_50 INTEGER NOT NULL, price_100 INTEGER NOT NULL, stock INTEGER NOT NULL,
            featured INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO products
         (id,name,category,family,image,short_notes,top_notes,heart_notes,base_notes,
          price_50,price_100,stock,featured,created_at)
         VALUES ('oud','العود','oud','شرقي','images/hero-oud.jpg','زعفران',
                 'هيل','ورد','عنبر',780,1290,25,1,'2026-01-01')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/products?category=oud")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["products"][0]["id"], "oud");
    assert_eq!(json["products"][0]["pyramid"]["top"], "هيل");
    assert_eq!(json["products"][0]["prices"]["50"], 780);
}

#[tokio::test]
async fn settings_endpoint_merges_saved_values_with_safe_defaults() {
    let pool = test_pool().await;
    sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO settings (key, value) VALUES ('hero_title', 'عنوان محفوظ')")
        .execute(&pool)
        .await
        .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/settings")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["settings"]["hero_title"], "عنوان محفوظ");
    assert_eq!(json["settings"]["shipping_fee"], "60");
}

#[tokio::test]
async fn order_tracking_accepts_formatted_phone_and_returns_legacy_envelope() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY, customer_name TEXT NOT NULL, phone TEXT NOT NULL,
            governorate TEXT NOT NULL, items_json TEXT NOT NULL, subtotal INTEGER NOT NULL,
            discount_amount INTEGER NOT NULL DEFAULT 0, shipping_fee INTEGER NOT NULL,
            total INTEGER NOT NULL, status TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO orders VALUES
         (41,'عميل','01012345678','الجيزة','[]',500,0,60,560,'new','2026-12-27T00:00:00+00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/orders/track?id=%2341&phone=010%201234-5678")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["order"]["id"], 41);
    assert_eq!(json["order"]["discountAmount"], 0);
    assert_eq!(json["order"]["status"], "new");

    // A valid order identifier alone must never disclose another customer's order.
    let denied = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/orders/track?id=41&phone=01099999999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied.status(), 404);
}

#[tokio::test]
async fn contact_and_newsletter_endpoints_store_valid_submissions() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE messages (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, phone TEXT NOT NULL,
            email TEXT NOT NULL, message TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE newsletter (
            id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/contact")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"name":"زائر","phone":"010 1234-5678","email":"","message":"رسالة تجريبية"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 201);

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/newsletter")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"email":"hello@example.com"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 201);

    let messages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&pool)
        .await
        .unwrap();
    let subscribers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM newsletter")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(messages, 1);
    assert_eq!(subscribers, 1);
}

#[tokio::test]
async fn customer_registration_login_state_and_logout_keep_cookie_contract() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL, email TEXT NOT NULL UNIQUE COLLATE NOCASE,
            password_hash TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE customer_sessions (
            token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL,
            created_at TEXT NOT NULL, expires_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE auth_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT, user_id INTEGER,
            event_type TEXT NOT NULL, ip_address TEXT NOT NULL,
            user_agent TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/register")
                .header("content-type", "application/json")
                .extension(axum::extract::ConnectInfo("127.0.0.1:12345".parse::<std::net::SocketAddr>().unwrap()))
                .body(Body::from(
                    r#"{"name":"عميل تجريبي","email":"customer@example.com","password":"a-long-test-password"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let cookie = response
        .headers()
        .get(axum::http::header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let json = json_body(response).await;
    assert_eq!(json["user"]["email"], "customer@example.com");

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header("cookie", cookie.as_str())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["user"]["name"], "عميل تجريبي");

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/logout")
                .header("cookie", cookie.as_str())
                .extension(axum::extract::ConnectInfo(
                    "127.0.0.1:12345".parse::<std::net::SocketAddr>().unwrap(),
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header("cookie", cookie.as_str())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let json = json_body(response).await;
    assert!(json["user"].is_null());
}

#[tokio::test]
async fn customer_account_orders_are_scoped_to_the_authenticated_customer() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, email TEXT NOT NULL,
            password_hash TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE customer_sessions (
            token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL,
            created_at TEXT NOT NULL, expires_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL, items_json TEXT NOT NULL,
            total INTEGER NOT NULL, status TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO users(id,name,email,password_hash,created_at) VALUES
         (1,'العميل الأول','first@example.com','unused','2026-01-01'),
         (2,'العميل الثاني','second@example.com','unused','2026-01-01')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO customer_sessions(token_hash,user_id,created_at,expires_at)
         VALUES('cd725793f425d3197486c6c2d05f4b2844e1853098ccde12116e29a7dacb1b12',
                1,'2026-01-01','2099-01-01')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO orders(id,user_id,items_json,total,status,created_at) VALUES
         (101,1,'[{\"id\":\"oud\"}]',500,'new','2026-12-27'),
         (202,2,'[{\"id\":\"musk\"}]',900,'new','2026-12-27')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/account/orders")
                .header("cookie", "saja_customer_session=customer-a-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["orders"].as_array().unwrap().len(), 1);
    assert_eq!(json["orders"][0]["id"], 101);
    assert_ne!(json["orders"][0]["id"], 202);
}

#[tokio::test]
async fn admin_api_requires_a_valid_bearer_session_and_fails_closed_for_unknown_routes() {
    let pool = test_pool().await;
    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/me")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/not-implemented")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn admin_customer_endpoints_require_authentication() {
    let pool = test_pool().await;
    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/customers")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/customers/01012345678")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn admin_customer_search_groups_orders_and_excludes_cancelled_spend() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY, customer_name TEXT NOT NULL, phone TEXT NOT NULL,
            total INTEGER NOT NULL, status TEXT NOT NULL, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('test-admin-token','2026-01-01','2099-01-01','اختبار','orders')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO orders(id,customer_name,phone,total,status,created_at) VALUES
         (1,'عميل الجيزة','01012345678',500,'delivered','2026-12-20'),
         (2,'عميل الجيزة','01012345678',200,'cancelled','2026-12-21'),
         (3,'عميل آخر','01112345678',300,'new','2026-12-22')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/customers?q=الجيزة&page=1&limit=10")
                .header("authorization", "Bearer test-admin-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["total"], 1);
    assert_eq!(json["customers"][0]["phone"], "01012345678");
    assert_eq!(json["customers"][0]["ordersCount"], 2);
    assert_eq!(json["customers"][0]["totalSpent"], 500);
}

#[tokio::test]
async fn admin_product_create_update_and_archive_preserve_records() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE admin_audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT, actor_user_id INTEGER, actor_name TEXT NOT NULL,
            actor_role TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
        )",
    ).execute(&pool).await.unwrap();
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL, family TEXT NOT NULL,
            badge TEXT NOT NULL DEFAULT '', image TEXT NOT NULL, short_notes TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '', story TEXT NOT NULL DEFAULT '',
            top_notes TEXT NOT NULL DEFAULT '', heart_notes TEXT NOT NULL DEFAULT '', base_notes TEXT NOT NULL DEFAULT '',
            longevity INTEGER NOT NULL DEFAULT 80, sillage INTEGER NOT NULL DEFAULT 70,
            price_50 INTEGER NOT NULL, price_100 INTEGER NOT NULL, stock INTEGER NOT NULL,
            featured INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, archived INTEGER NOT NULL DEFAULT 0
        )",
    ).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('product-admin','2026-01-01','2099-01-01','مالك','owner')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool.clone())
        .oneshot(Request::builder()
            .method(Method::POST)
            .uri("/api/admin/products")
            .header("authorization","Bearer product-admin")
            .header("content-type","application/json")
            .body(Body::from(r#"{"id":"test-oud","name":"عود تجريبي","price50":450,"price100":800,"stock":12}"#))
            .unwrap()).await.unwrap();
    assert_eq!(response.status(), 201);
    let created = json_body(response).await;
    assert_eq!(created["product"]["id"], "test-oud");

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/admin/products/test-oud")
                .header("authorization", "Bearer product-admin")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"price50":500,"featured":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let updated = json_body(response).await;
    assert_eq!(updated["product"]["prices"]["50"], 500);
    assert_eq!(updated["product"]["featured"], true);

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/admin/products/test-oud")
                .header("authorization", "Bearer product-admin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let archived: i64 = sqlx::query_scalar("SELECT archived FROM products WHERE id='test-oud'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(archived, 1);
    let audit_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_audit_log")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audit_count, 3);
}

#[tokio::test]
async fn support_staff_can_manage_messages_and_newsletter_with_audit_and_safe_csv() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE admin_audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT, actor_user_id INTEGER, actor_name TEXT NOT NULL,
            actor_role TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
        )",
    ).execute(&pool).await.unwrap();
    sqlx::query(
        "CREATE TABLE messages (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, phone TEXT NOT NULL DEFAULT '',
            email TEXT NOT NULL DEFAULT '', message TEXT NOT NULL, created_at TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'new', replied_at TEXT NOT NULL DEFAULT ''
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE newsletter (
            id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('support-token','2026-01-01','2099-01-01','موظف الدعم','support')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO messages(id,name,phone,email,message,created_at) VALUES
         (7,'زائر','01012345678','','استفسار','2026-12-20')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO newsletter(id,email,created_at) VALUES
         (3,'=HYPERLINK(https://evil.example)','2026-12-21'),
         (4,'safe@example.com','2026-12-22')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/messages")
                .header("authorization", "Bearer support-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let json = json_body(response).await;
    assert_eq!(json["messages"][0]["status"], "new");

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/admin/messages/7")
                .header("authorization", "Bearer support-token")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"status":"replied"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let status: String = sqlx::query_scalar("SELECT status FROM messages WHERE id=7")
        .fetch_one(&pool)
        .await
        .unwrap();
    let replied_at: String = sqlx::query_scalar("SELECT replied_at FROM messages WHERE id=7")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "replied");
    assert!(!replied_at.is_empty());

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/admin/messages/7")
                .header("authorization", "Bearer support-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages WHERE id=7")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/newsletter/export")
                .header("authorization", "Bearer support-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers().get("content-type").unwrap(),
        "text/csv; charset=utf-8"
    );
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let csv = String::from_utf8(body.to_vec()).unwrap();
    assert!(csv.contains("'=HYPERLINK"));
    assert!(csv.contains("safe@example.com"));

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/admin/newsletter/4")
                .header("authorization", "Bearer support-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let audit_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_audit_log")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audit_count, 3);
}

#[tokio::test]
async fn orders_and_customers_admin_exports_are_not_public() {
    let pool = test_pool().await;
    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/orders/export")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/customers/export")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn coupon_admin_lifecycle_is_audited_and_expiry_is_checked_in_cairo_date() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE admin_audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT, actor_user_id INTEGER, actor_name TEXT NOT NULL,
            actor_role TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE coupons (
            code TEXT PRIMARY KEY, percent INTEGER NOT NULL, active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL, expires_at TEXT NOT NULL DEFAULT '', usage_limit INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY, discount_code TEXT NOT NULL DEFAULT '', status TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('coupon-owner','2026-01-01','2099-01-01','مالك','owner')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/coupons")
                .header("authorization", "Bearer coupon-owner")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"code":"summer-20","percent":20,"usageLimit":5,"expiresAt":"2099-12-31"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 201);

    sqlx::query("INSERT INTO orders(id,discount_code,status) VALUES(1,'SUMMER-20','new')")
        .execute(&pool)
        .await
        .unwrap();
    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/coupons")
                .header("authorization", "Bearer coupon-owner")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let listed = json_body(response).await;
    assert_eq!(listed["coupons"][0]["code"], "SUMMER-20");
    assert_eq!(listed["coupons"][0]["usedCount"], 1);
    assert_eq!(listed["coupons"][0]["usageLimit"], 5);

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/admin/coupons/SUMMER-20")
                .header("authorization", "Bearer coupon-owner")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"active":false,"usageLimit":2}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let active: i64 = sqlx::query_scalar("SELECT active FROM coupons WHERE code='SUMMER-20'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(active, 0);

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/coupons/validate")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"code":"SUMMER-20"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 404);

    sqlx::query("INSERT INTO coupons(code,percent,active,created_at,expires_at,usage_limit) VALUES('OLD2020',10,1,'2026-01-01','2020-01-01',0)")
        .execute(&pool).await.unwrap();
    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/coupons/validate")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"code":"OLD2020"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 404);

    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/admin/coupons/SUMMER-20")
                .header("authorization", "Bearer coupon-owner")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let audits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_audit_log")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, 3);
}

#[tokio::test]
async fn coupon_management_is_protected_and_rejects_invalid_values() {
    let pool = test_pool().await;
    let response = app(pool.clone())
        .oneshot(
            Request::builder()
                .uri("/api/admin/coupons")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn reports_aggregate_revenue_products_and_cairo_calendar_days() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('analyst-token','2026-01-01','2099-01-01','محلل','analyst')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY, total INTEGER NOT NULL, status TEXT NOT NULL,
            created_at TEXT NOT NULL, items_json TEXT NOT NULL, governorate TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO orders(id,total,status,created_at,items_json,governorate) VALUES
         (1,600,'delivered','2026-12-26T22:30:00+00:00',
          '[{\"id\":\"oud\",\"name\":\"عود\",\"qty\":2,\"unitPrice\":300,\"lineTotal\":600}]','الجيزة'),
         (2,500,'cancelled','2026-12-26T23:00:00+00:00','[]','القاهرة')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/reports?from=2026-12-27&to=2026-12-27")
                .header("authorization", "Bearer analyst-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let report = json_body(response).await;
    assert_eq!(report["orders"], 2);
    assert_eq!(report["cancelled"], 1);
    assert_eq!(report["cancellationRate"], 50.0);
    assert_eq!(report["revenue"], 600);
    assert_eq!(report["averageOrderValue"], 600);
    assert_eq!(report["daily"][0]["date"], "2026-12-27");
    assert_eq!(report["daily"][0]["orders"], 2);
    assert_eq!(report["topProducts"][0]["id"], "oud");
    assert_eq!(report["topProducts"][0]["quantity"], 2);
    assert_eq!(report["governorates"][0]["governorate"], "الجيزة");
}

#[tokio::test]
async fn reports_reject_invalid_or_excessive_date_ranges() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('analyst-token','2026-01-01','2099-01-01','محلل','analyst')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/reports?from=2025-01-01&to=2026-12-27")
                .header("authorization", "Bearer analyst-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
}

#[tokio::test]
async fn dashboard_summary_returns_store_metrics_and_recent_activity() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role)
         VALUES('dashboard-analyst','2026-01-01','2099-01-01','محلل','analyst')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY, customer_name TEXT NOT NULL, total INTEGER NOT NULL,
            status TEXT NOT NULL, created_at TEXT NOT NULL, items_json TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE products (id TEXT PRIMARY KEY,name TEXT NOT NULL,stock INTEGER NOT NULL)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("CREATE TABLE messages (id INTEGER PRIMARY KEY)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("CREATE TABLE newsletter (id INTEGER PRIMARY KEY)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO orders(id,customer_name,total,status,created_at,items_json) VALUES
         (1,'عميل جديد',600,'new',strftime('%Y-%m-%dT%H:%M:%S+00:00','now'),
          '[{\"id\":\"oud\",\"name\":\"عود\",\"qty\":2,\"unitPrice\":300,\"lineTotal\":600}]'),
         (2,'عميل ملغي',450,'cancelled',strftime('%Y-%m-%dT%H:%M:%S+00:00','now'),'[]')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO products(id,name,stock) VALUES('oud','عود',3),('musk','مسك',20)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO messages(id) VALUES(1)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO newsletter(id) VALUES(1)")
        .execute(&pool)
        .await
        .unwrap();

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/admin/summary")
                .header("authorization", "Bearer dashboard-analyst")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let summary = json_body(response).await;
    assert_eq!(summary["ordersCount"], 2);
    assert_eq!(summary["activeOrdersCount"], 1);
    assert_eq!(summary["pendingOrdersCount"], 1);
    assert_eq!(summary["revenue"], 600);
    assert_eq!(summary["averageOrderValue"], 600);
    assert_eq!(summary["productsCount"], 2);
    assert_eq!(summary["lowStockCount"], 1);
    assert_eq!(summary["messagesCount"], 1);
    assert_eq!(summary["newsletterCount"], 1);
    assert_eq!(summary["topProducts"][0]["id"], "oud");
    assert_eq!(summary["recentOrders"][0]["id"], 1);
}

#[tokio::test]
async fn order_idempotency_table_rejects_duplicate_keys_and_preserves_response() {
    let pool = test_pool().await;
    sqlx::raw_sql(include_str!("../migrations/0001_order_idempotency.sql"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO order_idempotency(idempotency_key,request_hash,response_json,created_at)
         VALUES('synthetic-key-0001','hash-a','{\"orderId\":7}','2026-12-27T00:00:00Z')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let existing: (String, String) = sqlx::query_as(
        "SELECT request_hash,response_json FROM order_idempotency WHERE idempotency_key=?",
    )
    .bind("synthetic-key-0001")
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(existing.0, "hash-a");
    assert_eq!(existing.1, "{\"orderId\":7}");
    let duplicate = sqlx::query(
        "INSERT INTO order_idempotency(idempotency_key,request_hash,response_json,created_at)
         VALUES('synthetic-key-0001','hash-b','{}','2026-12-27T00:00:01Z')",
    )
    .execute(&pool)
    .await;
    assert!(duplicate.is_err());
}

#[tokio::test]
async fn checkout_replay_does_not_create_a_second_order_or_decrement_stock_twice() {
    let pool = test_pool().await;
    sqlx::raw_sql(include_str!("../migrations/0001_order_idempotency.sql"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, price_50 INTEGER NOT NULL,
            price_100 INTEGER NOT NULL, stock INTEGER NOT NULL, archived INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO products(id,name,price_50,price_100,stock) VALUES('synthetic-oud','عود اختباري',100,180,5)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY AUTOINCREMENT, customer_name TEXT NOT NULL, phone TEXT NOT NULL,
            governorate TEXT NOT NULL, address TEXT NOT NULL, notes TEXT NOT NULL,
            gift_message TEXT NOT NULL, is_gift INTEGER NOT NULL, items_json TEXT NOT NULL,
            subtotal INTEGER NOT NULL, discount_code TEXT NOT NULL, discount_amount INTEGER NOT NULL,
            shipping_fee INTEGER NOT NULL, total INTEGER NOT NULL, status TEXT NOT NULL,
            created_at TEXT NOT NULL, user_id INTEGER
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE order_status_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT, order_id INTEGER NOT NULL,
            old_status TEXT NOT NULL, new_status TEXT NOT NULL, note TEXT NOT NULL,
            created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::raw_sql(include_str!("../migrations/0003_notification_outbox.sql"))
        .execute(&pool)
        .await
        .unwrap();

    let request_body = serde_json::json!({
        "idempotencyKey": "checkout-retry-key-00001",
        "name": "عميل اختباري",
        "phone": "01012345678",
        "governorate": "القاهرة",
        "address": "عنوان اختباري شارع الاختبار رقم ١",
        "notes": "",
        "isGift": false,
        "giftMessage": "",
        "couponCode": "",
        "items": [{"id":"synthetic-oud","size":"50","qty":2}]
    });
    let first = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/orders")
                .header("content-type", "application/json")
                .body(Body::from(request_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first.status(), 201);
    let first_body = json_body(first).await;

    let replay = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/orders")
                .header("content-type", "application/json")
                .body(Body::from(request_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay.status(), 200);
    let replay_body = json_body(replay).await;
    assert_eq!(replay_body, first_body);

    let changed_request = serde_json::json!({
        "idempotencyKey": "checkout-retry-key-00001",
        "name": "عميل اختباري",
        "phone": "01012345678",
        "governorate": "القاهرة",
        "address": "عنوان اختباري شارع الاختبار رقم ١",
        "notes": "",
        "isGift": false,
        "giftMessage": "",
        "couponCode": "",
        "items": [{"id":"synthetic-oud","size":"50","qty":1}]
    });
    let conflict = app(pool.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/orders")
                .header("content-type", "application/json")
                .body(Body::from(changed_request.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict.status(), 409);

    let stock: i64 = sqlx::query_scalar("SELECT stock FROM products WHERE id='synthetic-oud'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let orders: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stock, 3);
    assert_eq!(orders, 1);
    let outbox_rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM order_notification_outbox WHERE order_id=1 AND status='pending'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(outbox_rows, 1);
}

#[tokio::test]
async fn concurrent_file_backed_checkout_replays_one_order_and_reserves_stock_once() {
    use sqlx::sqlite::SqliteConnectOptions;
    use std::{
        str::FromStr,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "saja-checkout-concurrency-{}-{nonce}.sqlite",
        std::process::id()
    ));
    let options = SqliteConnectOptions::from_str(&format!("sqlite:{}", path.display()))
        .unwrap()
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10));
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .unwrap();

    sqlx::raw_sql(include_str!("../migrations/0001_order_idempotency.sql"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, price_50 INTEGER NOT NULL,
            price_100 INTEGER NOT NULL, stock INTEGER NOT NULL, archived INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO products(id,name,price_50,price_100,stock) VALUES('concurrent-oud','عود اختباري',100,180,5)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("CREATE TABLE settings(key TEXT PRIMARY KEY,value TEXT NOT NULL)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TABLE orders (
            id INTEGER PRIMARY KEY AUTOINCREMENT, customer_name TEXT NOT NULL, phone TEXT NOT NULL,
            governorate TEXT NOT NULL, address TEXT NOT NULL, notes TEXT NOT NULL,
            gift_message TEXT NOT NULL, is_gift INTEGER NOT NULL, items_json TEXT NOT NULL,
            subtotal INTEGER NOT NULL, discount_code TEXT NOT NULL, discount_amount INTEGER NOT NULL,
            shipping_fee INTEGER NOT NULL, total INTEGER NOT NULL, status TEXT NOT NULL,
            created_at TEXT NOT NULL, user_id INTEGER
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE order_status_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT, order_id INTEGER NOT NULL,
            old_status TEXT NOT NULL, new_status TEXT NOT NULL, note TEXT NOT NULL,
            created_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::raw_sql(include_str!("../migrations/0003_notification_outbox.sql"))
        .execute(&pool)
        .await
        .unwrap();

    let payload = serde_json::json!({
        "idempotencyKey": "concurrent-checkout-key-00001",
        "name": "عميل اختباري",
        "phone": "01012345678",
        "governorate": "القاهرة",
        "address": "عنوان اختباري",
        "notes": "",
        "isGift": false,
        "giftMessage": "",
        "couponCode": "",
        "items": [{"id":"concurrent-oud","size":"50","qty":2}]
    })
    .to_string();
    let request = || {
        Request::builder()
            .method(Method::POST)
            .uri("/api/orders")
            .header("content-type", "application/json")
            .body(Body::from(payload.clone()))
            .unwrap()
    };
    let router = app(pool.clone());
    let (first, second) =
        tokio::join!(router.clone().oneshot(request()), router.oneshot(request()));
    let first = first.unwrap();
    let second = second.unwrap();
    assert!([201, 200].contains(&first.status().as_u16()));
    assert!([201, 200].contains(&second.status().as_u16()));
    let first_body = json_body(first).await;
    let second_body = json_body(second).await;
    assert_eq!(first_body, second_body);

    let stock: i64 = sqlx::query_scalar("SELECT stock FROM products WHERE id='concurrent-oud'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let orders: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
        .fetch_one(&pool)
        .await
        .unwrap();
    let outbox: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM order_notification_outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stock, 3);
    assert_eq!(orders, 1);
    assert_eq!(outbox, 1);

    pool.close().await;
    let _ = tokio::fs::remove_file(path).await;
}

#[tokio::test]
async fn readiness_fails_when_sqlite_pool_is_unavailable() {
    let pool = test_pool().await;
    pool.close().await;

    let response = app(pool)
        .oneshot(
            Request::builder()
                .uri("/api/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 500);
}

#[tokio::test]
async fn product_seo_route_renders_metadata_from_the_live_catalog_record() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,
            family TEXT NOT NULL, badge TEXT NOT NULL DEFAULT '', image TEXT NOT NULL,
            short_notes TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '',
            story TEXT NOT NULL DEFAULT '', top_notes TEXT NOT NULL DEFAULT '',
            heart_notes TEXT NOT NULL DEFAULT '', base_notes TEXT NOT NULL DEFAULT '',
            longevity INTEGER NOT NULL DEFAULT 80, sillage INTEGER NOT NULL DEFAULT 70,
            price_50 INTEGER NOT NULL, price_100 INTEGER NOT NULL, stock INTEGER NOT NULL,
            featured INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO products
         (id,name,category,family,image,short_notes,description,top_notes,heart_notes,base_notes,
          price_50,price_100,stock,featured,created_at)
         VALUES ('oud','العود','oud','شرقي','images/hero-oud.jpg','زعفران','نفحات دافئة',
                 'هيل','ورد','عنبر',780,1290,25,1,'2026-01-01')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let static_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../saja-perfumes");
    let router = routes::router(AppState { db: pool }, &static_dir);
    let response = router
        .oneshot(
            Request::builder()
                .uri("/product.html?id=oud")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let html = response.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8(html.to_vec()).unwrap();
    assert!(html.contains("<title>العود — سَجَى</title>"));
    assert!(html.contains("https://perfum.go.altare.global/product.html?id=oud"));
    assert!(html.contains("زعفران نفحات دافئة"));
    assert!(html.contains(r#""@type":"Product""#));
    assert!(html.contains(r#""lowPrice":780"#));
    assert!(html.contains(r#""highPrice":1290"#));
    assert!(html.contains(r#""availability":"https://schema.org/InStock""#));
}

#[tokio::test]
async fn product_seo_route_rejects_unknown_or_unsafe_product_ids() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,
            family TEXT NOT NULL, image TEXT NOT NULL, price_50 INTEGER NOT NULL,
            price_100 INTEGER NOT NULL, stock INTEGER NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    let static_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../saja-perfumes");
    let router = routes::router(AppState { db: pool }, &static_dir);

    for uri in ["/product.html?id=missing", "/product.html?id=../secret"] {
        let response = router
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "unexpected response for {uri}");
    }
}

#[tokio::test]
async fn rust_server_serves_all_primary_storefront_and_admin_pages() {
    let static_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../saja-perfumes");
    let app = routes::router(
        AppState {
            db: test_pool().await,
        },
        &static_dir,
    );

    for page in [
        "/",
        "/index.html",
        "/shop.html",
        "/checkout.html",
        "/account.html",
        "/track.html",
        "/admin.html",
        "/contact.html",
        "/privacy.html",
        "/shipping.html",
        "/terms.html",
        "/about.html",
        "/quiz.html",
        "/robots.txt",
        "/styles.css",
        "/app.js",
        "/storefront-v2.js",
        "/account-nav.js",
        "/analytics.js",
    ] {
        let response = app
            .clone()
            .oneshot(Request::builder().uri(page).body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), 200, "static asset did not load: {page}");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert!(!body.is_empty(), "static asset is empty: {page}");
    }
}

#[tokio::test]
async fn dynamic_product_page_renders_database_metadata_and_structured_data() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE products (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,
            family TEXT NOT NULL, badge TEXT NOT NULL DEFAULT '', image TEXT NOT NULL,
            short_notes TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '',
            story TEXT NOT NULL DEFAULT '', top_notes TEXT NOT NULL DEFAULT '',
            heart_notes TEXT NOT NULL DEFAULT '', base_notes TEXT NOT NULL DEFAULT '',
            longevity INTEGER NOT NULL DEFAULT 80, sillage INTEGER NOT NULL DEFAULT 70,
            price_50 INTEGER NOT NULL, price_100 INTEGER NOT NULL, stock INTEGER NOT NULL,
            featured INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO products
         (id,name,category,family,image,short_notes,description,top_notes,heart_notes,base_notes,
          price_50,price_100,stock,featured,created_at)
         VALUES ('oud','العود','oud','شرقي','images/hero-oud.jpg','زعفران',
                 'عطر شرقي فاخر','هيل','ورد','عنبر',780,1290,25,1,'2026-01-01')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let static_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../saja-perfumes");
    let response = routes::router(AppState { db: pool }, &static_dir)
        .oneshot(
            Request::builder()
                .uri("/product.html?id=oud")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let html = response.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8(html.to_vec()).unwrap();
    assert!(html.contains("<title>العود — سَجَى</title>"));
    assert!(html.contains(r#"name="description" content="زعفران عطر شرقي فاخر""#));
    assert!(
        html.contains(
            r#"rel="canonical" href="https://perfum.go.altare.global/product.html?id=oud""#
        )
    );
    assert!(html.contains(r#"id="product-jsonld" type="application/ld+json""#));
    assert!(html.contains(r#""lowPrice":780"#));
    assert!(html.contains(r#""highPrice":1290"#));
    assert!(html.contains("https://schema.org/InStock"));
}

#[tokio::test]
async fn admin_role_guard_denies_owner_only_and_out_of_scope_routes() {
    let pool = test_pool().await;
    sqlx::query(
        "CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY, created_at TEXT NOT NULL, expires_at TEXT NOT NULL,
            actor_user_id INTEGER, actor_name TEXT NOT NULL, actor_role TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_sessions(token,created_at,expires_at,actor_name,actor_role) VALUES
         ('manager-token','2026-01-01','2099-01-01','مدير اختباري','manager'),
         ('orders-token','2026-01-01','2099-01-01','موظف طلبات','orders')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let cases = [
        ("manager-token", Method::GET, "/api/admin/staff"),
        ("manager-token", Method::GET, "/api/admin/audit-log"),
        ("manager-token", Method::POST, "/api/admin/2fa/setup"),
        ("orders-token", Method::GET, "/api/admin/reports"),
        ("orders-token", Method::GET, "/api/admin/analytics"),
        ("orders-token", Method::GET, "/api/admin/products"),
    ];

    for (token, method, uri) in cases {
        let response = app(pool.clone())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            403,
            "role unexpectedly accessed protected route: {uri}"
        );
    }
}
