use crate::{error::AppError, routes::AppState, services::auth};
use axum::{
    Json,
    extract::{Path, State},
    http::HeaderMap,
};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: i64,
    author: String,
    rating: i64,
    comment: String,
    created_at: String,
    verified_purchase: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResponse {
    reviews: Vec<Review>,
    average: f64,
    count: usize,
    can_review: bool,
    already_reviewed: bool,
    review_message: String,
}
#[derive(Deserialize)]
pub struct CreateInput {
    rating: i64,
    comment: String,
}
pub async fn list(
    State(state): State<AppState>,
    Path(product_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<ListResponse>, AppError> {
    let user = auth::current_customer(&state.db, &headers).await?;
    let rows=sqlx::query("SELECT id,author,rating,comment,created_at,user_id FROM reviews WHERE product_id=? AND user_id IS NOT NULL ORDER BY id DESC").bind(&product_id).fetch_all(&state.db).await?;
    let mut reviews = Vec::new();
    let mut sum = 0_i64;
    for r in rows {
        let rating: i64 = r.try_get("rating")?;
        sum += rating;
        reviews.push(Review {
            id: r.try_get("id")?,
            author: r.try_get("author")?,
            rating,
            comment: r.try_get("comment")?,
            created_at: r.try_get("created_at")?,
            verified_purchase: r.try_get::<Option<i64>, _>("user_id")?.is_some(),
        });
    }
    let already = if let Some(u) = &user {
        sqlx::query("SELECT 1 FROM review_submissions WHERE product_id=? AND user_id=?")
            .bind(&product_id)
            .bind(u.id)
            .fetch_optional(&state.db)
            .await?
            .is_some()
    } else {
        false
    };
    let eligible = if let Some(u) = &user {
        eligible_order(&state.db, u.id, &product_id)
            .await?
            .is_some()
    } else {
        false
    };
    let message = if user.is_none() {
        "سجّل الدخول بحسابك الذي استخدمته عند الطلب لإضافة تقييم."
    } else if already {
        "لقد أضفت تقييمك لهذا العطر من قبل."
    } else if !eligible {
        "يمكنك تقييم هذا العطر بعد استلام طلبك."
    } else {
        ""
    };
    let count = reviews.len();
    Ok(Json(ListResponse {
        average: if count == 0 {
            0.0
        } else {
            (sum as f64 / count as f64 * 10.0).round() / 10.0
        },
        count,
        reviews,
        can_review: user.is_some() && eligible && !already,
        already_reviewed: already,
        review_message: message.to_owned(),
    }))
}
pub async fn create(
    State(state): State<AppState>,
    Path(product_id): Path<String>,
    headers: HeaderMap,
    Json(input): Json<CreateInput>,
) -> Result<(axum::http::StatusCode, Json<serde_json::Value>), AppError> {
    let user = auth::current_customer(&state.db, &headers)
        .await?
        .ok_or(AppError::Unauthorized("يجب تسجيل الدخول قبل إضافة تقييم."))?;
    let comment = input.comment.trim();
    if !(1..=5).contains(&input.rating) {
        return Err(AppError::BadRequest("اختر تقييماً من 1 إلى 5 نجوم."));
    }
    if !(5..=2000).contains(&comment.chars().count()) {
        return Err(AppError::BadRequest("اكتب رأيك من 5 إلى 2000 حرف."));
    }
    let exists = sqlx::query("SELECT 1 FROM products WHERE id=?")
        .bind(&product_id)
        .fetch_optional(&state.db)
        .await?
        .is_some();
    if !exists {
        return Err(AppError::NotFound("العطر غير موجود."));
    }
    let order = eligible_order(&state.db, user.id, &product_id)
        .await?
        .ok_or(AppError::Forbidden(
            "التقييم متاح فقط لمن طلب هذا العطر واستلمه بالفعل.",
        ))?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut tx = state.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO reviews(product_id,author,rating,comment,created_at,user_id,order_id)
         VALUES(?,?,?,?,?,?,?)",
    )
    .bind(&product_id)
    .bind(&user.name)
    .bind(input.rating)
    .bind(comment)
    .bind(&now)
    .bind(user.id)
    .bind(order)
    .execute(&mut *tx)
    .await?;
    let review_id = inserted.last_insert_rowid();
    let reservation = sqlx::query(
        "INSERT INTO review_submissions(user_id,product_id,review_id,created_at)
         VALUES(?,?,?,?)",
    )
    .bind(user.id)
    .bind(&product_id)
    .bind(review_id)
    .bind(&now)
    .execute(&mut *tx)
    .await;
    if let Err(sqlx::Error::Database(error)) = reservation {
        if error.is_unique_violation() {
            return Err(AppError::Conflict("سبق أن أضفت تقييماً لهذا العطر."));
        }
        return Err(AppError::Database(sqlx::Error::Database(error)));
    } else if let Err(error) = reservation {
        return Err(AppError::Database(error));
    }
    tx.commit().await?;
    Ok((
        axum::http::StatusCode::CREATED,
        Json(serde_json::json!({"id":review_id,"ok":true,"verifiedPurchase":true})),
    ))
}
async fn eligible_order(
    pool: &sqlx::SqlitePool,
    user_id: i64,
    product_id: &str,
) -> Result<Option<i64>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id,items_json FROM orders WHERE user_id=? AND status='delivered' ORDER BY id DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    for row in rows {
        let raw: String = row.try_get("items_json")?;
        let items: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
        if items.as_array().is_some_and(|a| {
            a.iter()
                .any(|i| i.get("id").and_then(|v| v.as_str()) == Some(product_id))
        }) {
            return Ok(Some(row.try_get("id")?));
        }
    }
    Ok(None)
}
