use axum::{Json, extract::State};
use serde::Serialize;
use sqlx::{Row, SqlitePool};

use crate::{error::AppError, routes::AppState};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProduct {
    id: String,
    name: String,
    category: String,
    family: String,
    badge: String,
    image: String,
    short_notes: String,
    description: String,
    top_notes: String,
    heart_notes: String,
    base_notes: String,
    longevity: i64,
    sillage: i64,
    prices: ProductPrices,
    stock: i64,
    featured: bool,
}

#[derive(Debug, Serialize)]
struct ProductPrices {
    #[serde(rename = "50")]
    size_50: i64,
    #[serde(rename = "100")]
    size_100: i64,
}

pub async fn list_public(
    State(state): State<AppState>,
) -> Result<Json<Vec<PublicProduct>>, AppError> {
    list_from_pool(&state.db).await.map(Json)
}

async fn list_from_pool(pool: &SqlitePool) -> Result<Vec<PublicProduct>, AppError> {
    // Tolerate legacy SQLite schemas where optional columns were added by later app versions.
    let rows = sqlx::query(
        "SELECT * FROM products ORDER BY featured DESC, created_at ASC, id ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut products = Vec::with_capacity(rows.len());
    for row in rows {
        let archived = row.try_get::<i64, _>("archived").unwrap_or(0) != 0;
        if archived {
            continue;
        }

        products.push(PublicProduct {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            category: row.try_get("category")?,
            family: row.try_get("family")?,
            badge: row.try_get("badge").unwrap_or_default(),
            image: row.try_get("image")?,
            short_notes: row.try_get("short_notes").unwrap_or_default(),
            description: row.try_get("description").unwrap_or_default(),
            top_notes: row.try_get("top_notes").unwrap_or_default(),
            heart_notes: row.try_get("heart_notes").unwrap_or_default(),
            base_notes: row.try_get("base_notes").unwrap_or_default(),
            longevity: row.try_get("longevity").unwrap_or(0),
            sillage: row.try_get("sillage").unwrap_or(0),
            prices: ProductPrices {
                size_50: row.try_get("price_50")?,
                size_100: row.try_get("price_100")?,
            },
            stock: row.try_get("stock").unwrap_or(0),
            featured: row.try_get::<i64, _>("featured").unwrap_or(0) != 0,
        });
    }

    Ok(products)
}

#[cfg(test)]
mod tests {
    use super::list_from_pool;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn public_catalog_tolerates_legacy_schema_without_optional_columns() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory database");

        sqlx::query(
            "CREATE TABLE products (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,
                family TEXT NOT NULL, image TEXT NOT NULL, price_50 INTEGER NOT NULL,
                price_100 INTEGER NOT NULL, stock INTEGER NOT NULL,
                featured INTEGER NOT NULL, created_at TEXT NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO products (id,name,category,family,image,price_50,price_100,stock,featured,created_at)
             VALUES ('visible','عطر ظاهر','oud','شرقي','images/hero-oud.jpg',500,900,5,1,'2026-01-01'),
                    ('second','عطر ثانٍ','oud','شرقي','images/hero-oud.jpg',600,1000,4,0,'2026-01-02')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let products = list_from_pool(&pool).await.unwrap();
        assert_eq!(products.len(), 2);
        assert_eq!(products[0].id, "visible");
        assert_eq!(products[0].prices.size_50, 500);
    }
}
