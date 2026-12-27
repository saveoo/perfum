use axum::{
    Json,
    extract::{Path, Query, State},
    response::Html,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use crate::{error::AppError, routes::AppState};

#[derive(Debug, Deserialize, Default)]
pub struct ProductQuery {
    category: Option<String>,
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ProductPageQuery {
    id: String,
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

/// Render the legacy product page with crawlable metadata from the authoritative
/// SQLite record. The storefront JavaScript remains unchanged and hydrates the
/// same product detail UI after the HTML response is received.
pub async fn seo_product_page(
    State(state): State<AppState>,
    Query(query): Query<ProductPageQuery>,
) -> Result<Html<String>, AppError> {
    let id = query.id.trim();
    if id.is_empty()
        || id.len() > 120
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::NotFound("العطر غير موجود."));
    }
    let row = sqlx::query("SELECT * FROM products WHERE id=? AND COALESCE(archived,0)=0")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound("العطر غير موجود."))?;
    let product = map_product(&row)?;
    let document_path = std::env::var_os("SAJA_STATIC_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("../saja-perfumes"))
        .join("product.html");
    let document = tokio::fs::read_to_string(document_path)
        .await
        .map_err(|_| AppError::Internal("تعذّر تحميل صفحة المنتج."))?;
    let seo = ProductSeo {
        product_id: id,
        name: &product.name,
        short_notes: &product.short_notes,
        description: &product.description,
        family: &product.family,
        image: &product.image,
        price_50: product.prices.size_50,
        price_100: product.prices.size_100,
        stock: product.stock,
    };
    let rendered = render_product_seo(&document, &seo);
    Ok(Html(rendered))
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn url_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn set_tag_value(document: &mut String, prefix: &str, suffix: &str, value: &str) {
    let Some(start) = document.find(prefix).map(|i| i + prefix.len()) else {
        return;
    };
    let Some(end_rel) = document[start..].find(suffix) else {
        return;
    };
    document.replace_range(start..start + end_rel, &html_escape(value));
}

struct ProductSeo<'a> {
    product_id: &'a str,
    name: &'a str,
    short_notes: &'a str,
    description: &'a str,
    family: &'a str,
    image: &'a str,
    price_50: i64,
    price_100: i64,
    stock: i64,
}

fn render_product_seo(document: &str, product: &ProductSeo<'_>) -> String {
    let ProductSeo {
        product_id,
        name,
        short_notes,
        description: product_description,
        family,
        image,
        price_50,
        price_100,
        stock,
    } = product;
    let description = [short_notes.trim(), product_description.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let description: String = description.chars().take(300).collect();
    let title = format!("{name} — سَجَى");
    let canonical = format!(
        "https://perfum.go.altare.global/product.html?id={}",
        url_component(product_id)
    );
    let image = if image.trim().is_empty() {
        "images/hero-oud.jpg"
    } else {
        image.trim()
    };
    let image_url = if image.starts_with("https://") {
        image.to_owned()
    } else {
        format!(
            "https://perfum.go.altare.global/{}",
            image.trim_start_matches('/')
        )
    };
    let prices = [*price_50, *price_100]
        .into_iter()
        .filter(|p| *p > 0)
        .collect::<Vec<_>>();
    let mut schema = serde_json::json!({
        "@context":"https://schema.org",
        "@type":"Product",
        "name":name,
        "description":description.clone(),
        "image":[image_url.clone()],
        "sku":product_id,
        "category":family,
        "brand":{"@type":"Brand","name":"سَجَى"}
    });
    if let (Some(low), Some(high)) = (prices.iter().min(), prices.iter().max()) {
        schema["offers"] = serde_json::json!({
            "@type":"AggregateOffer",
            "priceCurrency":"EGP",
            "lowPrice":low,
            "highPrice":high,
            "offerCount":prices.len(),
            "availability":if *stock > 0 {"https://schema.org/InStock"} else {"https://schema.org/OutOfStock"},
            "url":canonical.clone()
        });
    }
    let mut html = document.to_owned();
    if let Some(start) = html.to_ascii_lowercase().find("<title>") {
        if let Some(end_rel) = html[start..].to_ascii_lowercase().find("</title>") {
            let end = start + end_rel + "</title>".len();
            html.replace_range(
                start..end,
                &format!("<title>{}</title>", html_escape(&title)),
            );
        }
    }
    set_tag_value(
        &mut html,
        r#"<meta name="description" content=""#,
        "\"",
        &description,
    );
    set_tag_value(
        &mut html,
        r#"<link rel="canonical" href=""#,
        "\"",
        &canonical,
    );
    set_tag_value(
        &mut html,
        r#"<meta property="og:type" content=""#,
        "\"",
        "product",
    );
    set_tag_value(
        &mut html,
        r#"<meta property="og:title" content=""#,
        "\"",
        &title,
    );
    set_tag_value(
        &mut html,
        r#"<meta property="og:description" content=""#,
        "\"",
        &description,
    );
    set_tag_value(
        &mut html,
        r#"<meta property="og:url" content=""#,
        "\"",
        &canonical,
    );
    set_tag_value(
        &mut html,
        r#"<meta property="og:image" content=""#,
        "\"",
        &image_url,
    );
    set_tag_value(
        &mut html,
        r#"<meta name="twitter:title" content=""#,
        "\"",
        &title,
    );
    set_tag_value(
        &mut html,
        r#"<meta name="twitter:description" content=""#,
        "\"",
        &description,
    );
    set_tag_value(
        &mut html,
        r#"<meta name="twitter:image" content=""#,
        "\"",
        &image_url,
    );
    if !html.contains(r#"id="product-jsonld""#) {
        let json = serde_json::to_string(&schema)
            .unwrap_or_else(|_| "{}".to_owned())
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e");
        let script =
            format!(r#"<script id="product-jsonld" type="application/ld+json">{json}</script>"#);
        if let Some(head_end) = html.to_ascii_lowercase().find("</head>") {
            html.insert_str(head_end, &script);
        }
    }
    html
}

/// Generate a sitemap from the live, non-archived catalog instead of the
/// stale hand-maintained product list in the static XML file.
pub async fn sitemap(State(state): State<AppState>) -> Result<axum::response::Response, AppError> {
    let rows = sqlx::query("SELECT * FROM products ORDER BY id ASC")
        .fetch_all(&state.db)
        .await?;
    let today = chrono::Utc::now().date_naive().to_string();
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    let static_pages = [
        ("", "weekly", "1.0"),
        ("shop.html", "monthly", "0.6"),
        ("about.html", "monthly", "0.6"),
        ("shipping.html", "monthly", "0.6"),
        ("contact.html", "monthly", "0.6"),
        ("privacy.html", "monthly", "0.3"),
        ("terms.html", "monthly", "0.3"),
        ("quiz.html", "monthly", "0.5"),
    ];
    for (path, frequency, priority) in static_pages {
        xml.push_str(&format!(
            "<url><loc>https://perfum.go.altare.global/{path}</loc><lastmod>{today}</lastmod><changefreq>{frequency}</changefreq><priority>{priority}</priority></url>"
        ));
    }
    for row in rows {
        if row.try_get::<i64, _>("archived").unwrap_or(0) != 0 {
            continue;
        }
        let id: String = row.try_get("id")?;
        if id.is_empty()
            || id.len() > 120
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            continue;
        }
        xml.push_str(&format!(
            "<url><loc>https://perfum.go.altare.global/product.html?id={}</loc><lastmod>{today}</lastmod><changefreq>monthly</changefreq><priority>0.8</priority></url>",
            url_component(&id)
        ));
    }
    xml.push_str("</urlset>");
    axum::response::Response::builder()
        .header(
            axum::http::header::CONTENT_TYPE,
            "application/xml; charset=utf-8",
        )
        .body(axum::body::Body::from(xml))
        .map_err(|_| AppError::Internal("تعذّر إنشاء خريطة الموقع."))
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

#[cfg(test)]
mod seo_tests {
    use super::{ProductSeo, render_product_seo};

    #[test]
    fn product_seo_includes_escaped_metadata_and_structured_offer() {
        let source = r#"<!doctype html><html><head><title>Old</title><meta name="description" content="Old"><link rel="canonical" href="old"><meta property="og:type" content="website"><meta property="og:title" content="Old"><meta property="og:description" content="Old"><meta property="og:url" content="old"><meta property="og:image" content="old"><meta name="twitter:title" content="Old"><meta name="twitter:description" content="Old"><meta name="twitter:image" content="old"></head><body></body></html>"#;
        let html = render_product_seo(
            source,
            &ProductSeo {
                product_id: "oud-rose",
                name: "عطر <الورد>",
                short_notes: "ورد وعنبر",
                description: "تركيبة ناعمة",
                family: "شرقي",
                image: "images/rose.jpg",
                price_50: 450,
                price_100: 800,
                stock: 3,
            },
        );
        assert!(html.contains("<title>عطر &lt;الورد&gt; — سَجَى</title>"));
        assert!(html.contains("product.html?id=oud-rose"));
        assert!(html.contains("https://perfum.go.altare.global/images/rose.jpg"));
        assert!(html.contains(r#""@type":"Product""#));
        assert!(html.contains(r#""lowPrice":450"#));
        assert!(html.contains(r#""highPrice":800"#));
        assert!(html.contains(r#""availability":"https://schema.org/InStock""#));
        assert!(html.contains(r#"id="product-jsonld""#));
    }

    #[test]
    fn product_seo_encodes_canonical_id_and_omits_empty_offer() {
        let source = r#"<html><head><title>Old</title><meta name="description" content=""><link rel="canonical" href=""><meta property="og:type" content=""><meta property="og:title" content=""><meta property="og:description" content=""><meta property="og:url" content=""><meta property="og:image" content=""><meta name="twitter:title" content=""><meta name="twitter:description" content=""><meta name="twitter:image" content=""></head></html>"#;
        let html = render_product_seo(
            source,
            &ProductSeo {
                product_id: "oud rose",
                name: "عود",
                short_notes: "",
                description: "",
                family: "شرقي",
                image: "https://cdn.example/image.jpg",
                price_50: 0,
                price_100: 0,
                stock: 0,
            },
        );
        assert!(html.contains("id=oud%20rose"));
        assert!(!html.contains(r#""availability":"https://schema.org/OutOfStock""#));
        assert!(!html.contains(r#""offers""#));
        assert!(html.contains("https://cdn.example/image.jpg"));
    }
}
