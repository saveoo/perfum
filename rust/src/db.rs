use std::{path::Path, time::Duration};

use sqlx::{
    Row, Sqlite, SqlitePool, Transaction,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};

pub async fn connect(path: &Path) -> anyhow::Result<SqlitePool> {
    anyhow::ensure!(
        path.is_file(),
        "database file does not exist at {}; refusing to create an empty store database",
        path.display()
    );

    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(false)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::query("SELECT 1").execute(&pool).await?;
    apply_migrations(&pool).await?;
    Ok(pool)
}

/// Applies additive compatibility migrations for databases initialized by the
/// legacy Python server. Core catalog/order tables must already exist; this
/// prevents an empty or incorrectly configured file from becoming a blank store.
pub async fn apply_migrations(pool: &SqlitePool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;

    for table in ["products", "orders"] {
        let exists: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?")
                .bind(table)
                .fetch_one(&mut *tx)
                .await?;
        anyhow::ensure!(
            exists == 1,
            "legacy database is missing required table '{table}'; refusing automatic initialization"
        );
    }

    sqlx::raw_sql(include_str!("../migrations/0001_order_idempotency.sql"))
        .execute(&mut *tx)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0002_legacy_compat.sql"))
        .execute(&mut *tx)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0003_notification_outbox.sql"))
        .execute(&mut *tx)
        .await?;

    // These are the additive column migrations performed by Python init_db().
    for (table, column, definition) in [
        ("orders", "discount_code", "TEXT NOT NULL DEFAULT ''"),
        ("orders", "discount_amount", "INTEGER NOT NULL DEFAULT 0"),
        ("orders", "user_id", "INTEGER REFERENCES users(id)"),
        ("orders", "gift_message", "TEXT NOT NULL DEFAULT ''"),
        ("orders", "is_gift", "INTEGER NOT NULL DEFAULT 0"),
        ("products", "archived", "INTEGER NOT NULL DEFAULT 0"),
        ("coupons", "expires_at", "TEXT NOT NULL DEFAULT ''"),
        ("coupons", "usage_limit", "INTEGER NOT NULL DEFAULT 0"),
        ("messages", "status", "TEXT NOT NULL DEFAULT 'new'"),
        ("messages", "replied_at", "TEXT NOT NULL DEFAULT ''"),
        ("reviews", "user_id", "INTEGER REFERENCES users(id)"),
        ("reviews", "order_id", "INTEGER REFERENCES orders(id)"),
        (
            "analytics_meta",
            "last_cleanup_date",
            "TEXT NOT NULL DEFAULT ''",
        ),
        ("admin_sessions", "actor_user_id", "INTEGER"),
        (
            "admin_sessions",
            "actor_name",
            "TEXT NOT NULL DEFAULT 'مالك المتجر'",
        ),
        (
            "admin_sessions",
            "actor_role",
            "TEXT NOT NULL DEFAULT 'owner'",
        ),
        ("admin_sessions", "expires_at", "TEXT NOT NULL DEFAULT ''"),
    ] {
        ensure_column(&mut tx, table, column, definition).await?;
    }

    // Backfill a unique review reservation after legacy review columns are present.
    sqlx::raw_sql(include_str!("../migrations/0004_review_submissions.sql"))
        .execute(&mut *tx)
        .await?;

    // Reproduce the legacy, loss-preserving extraction of gift-card text.
    let legacy_gifts = sqlx::query(
        "SELECT id,notes FROM orders
         WHERE COALESCE(gift_message,'')='' AND notes LIKE '%[تغليف هدية]%'",
    )
    .fetch_all(&mut *tx)
    .await?;
    for row in legacy_gifts {
        let id: i64 = row.try_get("id")?;
        let notes: String = row.try_get("notes")?;
        let marker = "[تغليف هدية] ";
        let Some(start) = notes.find(marker) else {
            continue;
        };
        let prefix = notes[..start]
            .trim_matches(|ch| ch == ' ' || ch == '|')
            .to_owned();
        let mut gift = notes[start + marker.len()..].trim().to_owned();
        if gift == "بدون رسالة مكتوبة" {
            gift.clear();
        }
        sqlx::query("UPDATE orders SET notes=?,gift_message=?,is_gift=1 WHERE id=?")
            .bind(prefix)
            .bind(gift)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }

    // Preserve the current order state as the first history event exactly once.
    sqlx::query(
        "INSERT INTO order_status_history(order_id,old_status,new_status,note,created_at)
         SELECT o.id,'',o.status,'الحالة المسجلة قبل تفعيل سجل الحالات',o.created_at
         FROM orders o
         WHERE NOT EXISTS (
             SELECT 1 FROM order_status_history h WHERE h.order_id=o.id
         )",
    )
    .execute(&mut *tx)
    .await?;

    for statement in [
        "CREATE INDEX IF NOT EXISTS idx_analytics_events_created ON analytics_events(created_at)",
        "CREATE INDEX IF NOT EXISTS idx_analytics_events_visitor ON analytics_events(visitor_hash,created_at)",
        "CREATE INDEX IF NOT EXISTS idx_orders_created_at ON orders(created_at)",
        "CREATE INDEX IF NOT EXISTS idx_products_stock ON products(stock)",
        "CREATE INDEX IF NOT EXISTS idx_customer_sessions_expiry ON customer_sessions(expires_at)",
        "CREATE INDEX IF NOT EXISTS idx_auth_events_ip_time ON auth_events(ip_address,event_type,created_at)",
        "CREATE INDEX IF NOT EXISTS idx_auth_events_user_time ON auth_events(user_id,created_at)",
        "CREATE INDEX IF NOT EXISTS idx_order_status_history_order ON order_status_history(order_id,id DESC)",
        "CREATE INDEX IF NOT EXISTS idx_order_internal_notes_order ON order_internal_notes(order_id,id DESC)",
        "CREATE INDEX IF NOT EXISTS idx_orders_phone ON orders(phone)",
        "CREATE INDEX IF NOT EXISTS idx_orders_status_date ON orders(status,created_at)",
        "CREATE INDEX IF NOT EXISTS idx_reviews_user_product ON reviews(user_id,product_id) WHERE user_id IS NOT NULL",
        "CREATE INDEX IF NOT EXISTS idx_messages_status ON messages(status,id DESC)",
        "CREATE INDEX IF NOT EXISTS idx_admin_audit_created ON admin_audit_log(created_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_admin_sessions_actor ON admin_sessions(actor_user_id)",
    ] {
        sqlx::query(statement).execute(&mut *tx).await?;
    }

    tx.commit().await?;
    Ok(())
}

async fn ensure_column(
    tx: &mut Transaction<'_, Sqlite>,
    table: &str,
    column: &str,
    definition: &str,
) -> anyhow::Result<()> {
    // All table/column/definition arguments come from the fixed allow-list above.
    let rows = sqlx::query(&format!("PRAGMA table_info({table})"))
        .fetch_all(&mut **tx)
        .await?;
    let mut found = false;
    for row in rows {
        let name: String = row.try_get("name")?;
        if name == column {
            found = true;
            break;
        }
    }
    if !found {
        sqlx::query(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {definition}"
        ))
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn refuses_to_initialize_an_empty_database_file() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        assert!(apply_migrations(&pool).await.is_err());
    }

    #[tokio::test]
    async fn legacy_schema_migrations_are_additive_idempotent_and_preserve_gift_notes() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        for statement in [
            "CREATE TABLE products(id TEXT PRIMARY KEY,stock INTEGER NOT NULL,created_at TEXT NOT NULL)",
            "CREATE TABLE orders(id INTEGER PRIMARY KEY,phone TEXT NOT NULL,notes TEXT NOT NULL,status TEXT NOT NULL,created_at TEXT NOT NULL)",
        ] {
            sqlx::query(statement).execute(&pool).await.unwrap();
        }
        sqlx::query(
            "INSERT INTO orders(id,phone,notes,status,created_at)
             VALUES(41,'01012345678','اتصل قبل التوصيل | [تغليف هدية] عيد ميلاد سعيد','new','2026-12-27T00:00:00Z')",
        )
        .execute(&pool)
        .await
        .unwrap();

        apply_migrations(&pool).await.unwrap();

        sqlx::query(
            "INSERT INTO users(name,email,password_hash,created_at)
             VALUES('Review owner','review-owner@example.test','synthetic-hash','2026-12-28T00:00:00Z')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO reviews(product_id,author,rating,comment,created_at,user_id,order_id)
             VALUES('test-product','Review owner',5,'Legacy review','2026-12-28T00:00:00Z',1,NULL)",
        )
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO reviews(product_id,author,rating,comment,created_at,user_id,order_id)
             VALUES('test-product','Review owner',4,'Second legacy review','2026-12-28T00:01:00Z',1,NULL)",
        )
        .execute(&pool)
        .await
        .unwrap();

        apply_migrations(&pool).await.unwrap();

        let order = sqlx::query("SELECT notes,gift_message,is_gift FROM orders WHERE id=41")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(order.get::<String, _>("notes"), "اتصل قبل التوصيل");
        assert_eq!(order.get::<String, _>("gift_message"), "عيد ميلاد سعيد");
        assert_eq!(order.get::<i64, _>("is_gift"), 1);

        let history_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM order_status_history WHERE order_id=41")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(history_count, 1);

        let preserved_reviews: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM reviews WHERE user_id=1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(preserved_reviews, 2);
        let review_reservations: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM review_submissions WHERE user_id=1 AND product_id='test-product'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(review_reservations, 1);
        let duplicate_reservation = sqlx::query(
            "INSERT INTO review_submissions(user_id,product_id,review_id,created_at)
             VALUES(1,'test-product',2,'2026-12-28T00:00:00Z')",
        )
        .execute(&pool)
        .await;
        assert!(duplicate_reservation.is_err());

        let idempotency_table_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='order_idempotency'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(idempotency_table_count, 1);

        let outbox_table_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='order_notification_outbox'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(outbox_table_count, 1);
    }
}
