use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use crate::{error::AppError, routes::AppState};

#[derive(Debug, Deserialize, Default)]
pub struct ProductQuery {
    category: Option<String>,
    q: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProductsResponse {
    products: Vec<PublicProduct>,
}

#[derive(Debug, Serialize)]
pub struct ProductResponse {
    product: PublicProduct,
}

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
    story: String,
    pyramid: ProductPyramid,
    longevity: i64,
    sillage: i64,
    prices: ProductPrices,
    stock: i64,
    featured: bool,
}

#[derive(Debug, Serialize)]
struct ProductPyramid {
    top: String,
    heart: String,
    base: String,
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
    Query(query): Query<ProductQuery>,
) -> Result<Json<ProductsResponse>, AppError> {
    let products = list_from_pool(&state.db, &query).await?;
    Ok(Json(ProductsResponse { products }))
}

pub async fn get_public(
    State(state): State<AppState>,
    Path(product_id): Path<String>,
) -> Result<Json<ProductResponse>, AppError> {
    let row = sqlx::query("SELECT * FROM products WHERE id = ?")
        .bind(product_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("العطر غير موجود."))?;

    if row.try_get::<i64, _>("archived").unwrap_or(0) != 0 {
        return Err(AppError::NotFound("العطر غير موجود."));
    }

    Ok(Json(ProductResponse {
        product: map_product(&row)?,
    }))
}

async fn list_from_pool(
    pool: &SqlitePool,
    query: &ProductQuery,
) -> Result<Vec<PublicProduct>, AppError> {
    // Tolerate legacy SQLite schemas where optional columns were added by later app versions.
    let rows = sqlx::query("SELECT * FROM products ORDER BY featured DESC, created_at ASC, id ASC")
        .fetch_all(pool)
        .await?;

    let category = query.category.as_deref().unwrap_or_default().trim();
    let needle = query.q.as_deref().unwrap_or_default().trim().to_lowercase();

    let mut products = Vec::with_capacity(rows.len());
    for row in rows {
        if row.try_get::<i64, _>("archived").unwrap_or(0) != 0 {
            continue;
        }

        let product = map_product(&row)?;
        if !category.is_empty() && category != "all" && product.category != category {
            continue;
        }
        if !needle.is_empty() {
            let haystack = [
                product.name.as_str(),
                product.short_notes.as_str(),
                product.description.as_str(),
                product.pyramid.top.as_str(),
                product.pyramid.heart.as_str(),
                product.pyramid.base.as_str(),
            ]
            .join(" ")
            .to_lowercase();
            if !haystack.contains(&needle) {
                continue;
            }
        }
        products.push(product);
    }

    Ok(products)
}

pub(crate) fn map_product(row: &SqliteRow) -> Result<PublicProduct, sqlx::Error> {
    Ok(PublicProduct {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        category: row.try_get("category")?,
        family: row.try_get("family")?,
        badge: row.try_get("badge").unwrap_or_default(),
        image: row.try_get("image")?,
        short_notes: row.try_get("short_notes").unwrap_or_default(),
        description: row.try_get("description").unwrap_or_default(),
        story: row.try_get("story").unwrap_or_default(),
        pyramid: ProductPyramid {
            top: row.try_get("top_notes").unwrap_or_default(),
            heart: row.try_get("heart_notes").unwrap_or_default(),
            base: row.try_get("base_notes").unwrap_or_default(),
        },
        longevity: row.try_get("longevity").unwrap_or(0),
        sillage: row.try_get("sillage").unwrap_or(0),
        prices: ProductPrices {
            size_50: row.try_get("price_50")?,
            size_100: row.try_get("price_100")?,
        },
        stock: row.try_get("stock").unwrap_or(0),
        featured: row.try_get::<i64, _>("featured").unwrap_or(0) != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::{ProductQuery, list_from_pool};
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
                    ('second','عطر ثانٍ','floral','زهري','images/hero-oud.jpg',600,1000,4,0,'2026-01-02')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let all = list_from_pool(&pool, &ProductQuery::default())
            .await
            .unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "visible");
        assert_eq!(all[0].prices.size_50, 500);

        let filtered = list_from_pool(
            &pool,
            &ProductQuery {
                category: Some("oud".to_owned()),
                q: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "visible");
    }
}
