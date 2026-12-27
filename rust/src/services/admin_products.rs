use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{QueryBuilder, Row, Sqlite};

use crate::{
    error::AppError,
    routes::AppState,
    services::{admin::AdminActor, products::map_product},
};

#[derive(Debug, Deserialize)]
pub struct ProductFilters {
    q: Option<String>,
    archived: Option<i64>,
}

fn string(input: &Value, key: &str, default: &str) -> String {
    input
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or(default)
        .trim()
        .to_owned()
}

fn integer(input: &Value, key: &str, default: i64) -> Result<i64, AppError> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Number(n)) => n.as_i64().ok_or(AppError::BadRequest(
            "الأسعار والمخزون يجب أن تكون أعداداً صحيحة.",
        )),
        Some(Value::String(s)) => s
            .parse::<i64>()
            .map_err(|_| AppError::BadRequest("الأسعار والمخزون يجب أن تكون أعداداً صحيحة.")),
        _ => Err(AppError::BadRequest(
            "الأسعار والمخزون يجب أن تكون أعداداً صحيحة.",
        )),
    }
}

fn bool_value(input: &Value, key: &str) -> Result<bool, AppError> {
    match input.get(key) {
        Some(Value::Bool(v)) => Ok(*v),
        Some(Value::Number(n)) => Ok(n.as_i64().unwrap_or(0) != 0),
        _ => Err(AppError::BadRequest("قيمة التمييز أو الأرشفة غير صحيحة.")),
    }
}

fn product_json(row: &sqlx::sqlite::SqliteRow) -> Result<Value, AppError> {
    let mut product = serde_json::to_value(map_product(row)?)
        .map_err(|_| AppError::BadRequest("تعذّر تجهيز بيانات العطر."))?;
    product["archived"] = Value::Bool(row.try_get::<i64, _>("archived").unwrap_or(0) != 0);
    Ok(product)
}

pub async fn list(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
    Query(query): Query<ProductFilters>,
) -> Result<Json<Value>, AppError> {
    let search = query
        .q
        .as_deref()
        .unwrap_or("")
        .trim()
        .chars()
        .take(100)
        .collect::<String>();
    let include_archived = query.archived.unwrap_or(0) == 1;
    let mut sql = String::from("SELECT * FROM products");
    let mut clauses = Vec::new();
    if !include_archived {
        clauses.push("archived = 0");
    }
    if !search.is_empty() {
        clauses.push("(name LIKE ? OR category LIKE ? OR family LIKE ? OR id LIKE ?)");
    }
    if !clauses.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&clauses.join(" AND "));
    }
    sql.push_str(" ORDER BY archived ASC, featured DESC, created_at ASC");
    let mut q = sqlx::query(&sql);
    if !search.is_empty() {
        let like = format!("%{search}%");
        q = q
            .bind(like.clone())
            .bind(like.clone())
            .bind(like.clone())
            .bind(like);
    }
    let rows = q.fetch_all(&state.db).await?;
    let products = rows
        .iter()
        .map(product_json)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(serde_json::json!({"products":products})))
}

pub async fn create(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Json(input): Json<Value>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let raw_id = string(&input, "id", "").to_ascii_lowercase();
    let id = raw_id
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let name = string(&input, "name", "");
    let category = string(&input, "category", "oud");
    let family = string(&input, "family", "عود وشرقي");
    let badge = string(&input, "badge", "");
    let image = string(&input, "image", "images/hero-oud.jpg");
    let short_notes = string(&input, "shortNotes", "");
    let description = string(&input, "description", "");
    let story = string(&input, "story", "");
    let top_notes = string(&input, "topNotes", "");
    let heart_notes = string(&input, "heartNotes", "");
    let base_notes = string(&input, "baseNotes", "");
    let price_50 = integer(&input, "price50", 0)?;
    let price_100 = integer(&input, "price100", 0)?;
    let stock = integer(&input, "stock", 20)?;
    if id.is_empty()
        || id.len() > 80
        || name.is_empty()
        || name.chars().count() > 160
        || price_50 <= 0
        || price_100 <= 0
        || stock < 0
    {
        return Err(AppError::BadRequest(
            "أدخل المعرّف والاسم والسعرين والمخزون بشكل صحيح.",
        ));
    }
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO products (id,name,category,family,badge,image,short_notes,description,story,top_notes,heart_notes,base_notes,longevity,sillage,price_50,price_100,stock,featured,created_at,archived) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,85,75,?,?,?,0,?,0)"
    ).bind(&id).bind(&name).bind(&category).bind(&family).bind(&badge).bind(&image)
     .bind(&short_notes).bind(&description).bind(&story).bind(&top_notes).bind(&heart_notes).bind(&base_notes)
     .bind(price_50).bind(price_100).bind(stock).bind(&now)
     .execute(&mut *tx).await;
    if let Err(error) = inserted {
        if let sqlx::Error::Database(db_error) = &error {
            if db_error.is_unique_violation() {
                return Err(AppError::Conflict("يوجد عطر بنفس المعرّف بالفعل."));
            }
        }
        return Err(error.into());
    }
    audit(&mut tx, &actor, "product_created", &id, &now).await?;
    tx.commit().await?;
    let row = sqlx::query("SELECT * FROM products WHERE id=?")
        .bind(&id)
        .fetch_one(&state.db)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({"product":product_json(&row)?})),
    ))
}

pub async fn update(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<String>,
    Json(input): Json<Value>,
) -> Result<Json<Value>, AppError> {
    if id.is_empty() || id.len() > 80 {
        return Err(AppError::BadRequest("معرّف العطر غير صالح."));
    }
    let mut builder = QueryBuilder::<Sqlite>::new("UPDATE products SET ");
    let mut separated = builder.separated(", ");
    let mut count = 0usize;
    for (key, column) in [
        ("price50", "price_50"),
        ("price100", "price_100"),
        ("stock", "stock"),
        ("longevity", "longevity"),
        ("sillage", "sillage"),
    ] {
        if input.get(key).is_some() {
            let value = integer(&input, key, 0)?;
            if value < 0 || (key.starts_with("price") && value == 0) {
                return Err(AppError::BadRequest("قيمة رقمية غير صالحة."));
            }
            separated
                .push(format!("{column} = "))
                .push_bind_unseparated(value);
            count += 1;
        }
    }
    for (key, column) in [
        ("name", "name"),
        ("category", "category"),
        ("family", "family"),
        ("badge", "badge"),
        ("image", "image"),
        ("shortNotes", "short_notes"),
        ("description", "description"),
        ("story", "story"),
        ("topNotes", "top_notes"),
        ("heartNotes", "heart_notes"),
        ("baseNotes", "base_notes"),
    ] {
        if input.get(key).is_some() {
            let value = string(&input, key, "");
            if key == "name" && value.is_empty() {
                return Err(AppError::BadRequest("اسم العطر لا يمكن أن يكون فارغاً."));
            }
            separated
                .push(format!("{column} = "))
                .push_bind_unseparated(value);
            count += 1;
        }
    }
    for (key, column) in [("featured", "featured"), ("archived", "archived")] {
        if input.get(key).is_some() {
            let value = i64::from(bool_value(&input, key)?);
            separated
                .push(format!("{column} = "))
                .push_bind_unseparated(value);
            count += 1;
        }
    }
    if count == 0 {
        return Err(AppError::BadRequest("لا توجد بيانات للتحديث."));
    }
    builder.push(" WHERE id = ").push_bind(&id);
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let result = builder.build().execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("العطر غير موجود."));
    }
    audit(&mut tx, &actor, "product_updated", &id, &now).await?;
    tx.commit().await?;
    let row = sqlx::query("SELECT * FROM products WHERE id=?")
        .bind(&id)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(serde_json::json!({"product":product_json(&row)?})))
}

pub async fn archive(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    if id.is_empty() || id.len() > 80 {
        return Err(AppError::BadRequest("معرّف العطر غير صالح."));
    }
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let result = sqlx::query("UPDATE products SET archived=1 WHERE id=?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("العطر غير موجود."));
    }
    audit(&mut tx, &actor, "product_archived", &id, &now).await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true,"archived":true})))
}

async fn audit(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    actor: &AdminActor,
    action: &str,
    target: &str,
    now: &str,
) -> Result<(), AppError> {
    sqlx::query("INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at) VALUES(?,?,?,?,?,?)")
        .bind(actor.user_id).bind(&actor.name).bind(&actor.role).bind(action).bind(target).bind(now)
        .execute(&mut **tx).await?;
    Ok(())
}
