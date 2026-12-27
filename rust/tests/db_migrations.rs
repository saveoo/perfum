use saja_perfumes::db::apply_migrations;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

async fn legacy_pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();

    sqlx::raw_sql(
        r#"
        CREATE TABLE products (id TEXT PRIMARY KEY, stock INTEGER NOT NULL);
        CREATE TABLE orders (
            id INTEGER PRIMARY KEY,
            phone TEXT NOT NULL,
            status TEXT NOT NULL,
            notes TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE coupons (
            code TEXT PRIMARY KEY,
            percent INTEGER NOT NULL,
            active INTEGER NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE messages (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            phone TEXT NOT NULL DEFAULT '',
            email TEXT NOT NULL DEFAULT '',
            message TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE reviews (
            id INTEGER PRIMARY KEY,
            product_id TEXT NOT NULL,
            author TEXT NOT NULL,
            rating INTEGER NOT NULL,
            comment TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE admin_sessions (
            token TEXT PRIMARY KEY,
            created_at TEXT NOT NULL
        );
        INSERT INTO products VALUES ('legacy-oud', 17);
        INSERT INTO orders VALUES (
            41, '01000000000', 'shipped',
            'موعد مناسب | [تغليف هدية] ألف مبروك | من العائلة',
            '2026-12-26T12:00:00+00:00'
        );
        INSERT INTO coupons VALUES (
            'OLD10', 10, 1, '2026-12-01T00:00:00+00:00'
        );
        INSERT INTO messages VALUES (
            1, 'عميل تجريبي', '', '', 'رسالة محفوظة',
            '2026-12-26T12:00:00+00:00'
        );
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    pool
}

#[tokio::test]
async fn rust_migrations_preserve_legacy_rows_and_extract_gift_message_losslessly() {
    let pool = legacy_pool().await;

    apply_migrations(&pool).await.unwrap();

    let order = sqlx::query(
        "SELECT id,status,notes,gift_message,is_gift FROM orders WHERE id=41",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    use sqlx::Row;
    assert_eq!(order.try_get::<i64, _>("id").unwrap(), 41);
    assert_eq!(order.try_get::<String, _>("status").unwrap(), "shipped");
    assert_eq!(order.try_get::<String, _>("notes").unwrap(), "موعد مناسب");
    assert_eq!(
        order.try_get::<String, _>("gift_message").unwrap(),
        "ألف مبروك | من العائلة"
    );
    assert_eq!(order.try_get::<i64, _>("is_gift").unwrap(), 1);

    let product_stock: i64 =
        sqlx::query_scalar("SELECT stock FROM products WHERE id='legacy-oud'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(product_stock, 17);

    let coupon_percent: i64 =
        sqlx::query_scalar("SELECT percent FROM coupons WHERE code='OLD10'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(coupon_percent, 10);

    let history_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_status_history WHERE order_id=41")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(history_count, 1);
}

#[tokio::test]
async fn rust_legacy_migrations_are_safe_to_run_twice() {
    let pool = legacy_pool().await;

    apply_migrations(&pool).await.unwrap();
    apply_migrations(&pool).await.unwrap();

    let order_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM orders WHERE id=41")
            .fetch_one(&pool)
            .await
            .unwrap();
    let history_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_status_history WHERE order_id=41")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(order_count, 1);
    assert_eq!(history_count, 1);
}
