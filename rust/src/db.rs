use std::{path::Path, time::Duration};

use sqlx::{
    SqlitePool,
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

/// Applies only additive, idempotent migrations. Existing customer, product,
/// order, and credential rows are never rewritten by this migration.
pub async fn apply_migrations(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::raw_sql(include_str!("../migrations/0001_order_idempotency.sql"))
        .execute(pool)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn additive_migrations_are_safe_to_run_more_than_once() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        apply_migrations(&pool).await.unwrap();
        apply_migrations(&pool).await.unwrap();

        let table_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='order_idempotency'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let index_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_order_idempotency_created_at'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(table_count, 1);
        assert_eq!(index_count, 1);
    }
}
