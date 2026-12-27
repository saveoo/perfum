use axum::{
    Extension, Json,
    extract::{Path, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{Row, Sqlite};

use crate::{error::AppError, routes::AppState, services::admin::AdminActor};

#[derive(Debug, Deserialize)]
pub struct MessageStatusInput {
    status: String,
}

fn csv_cell(value: &str) -> String {
    let safe = if value
        .chars()
        .next()
        .is_some_and(|ch| matches!(ch, '=' | '+' | '-' | '@' | '\t' | '\r'))
    {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

pub async fn messages(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query("SELECT id,name,phone,email,message,created_at,status,replied_at FROM messages ORDER BY id DESC")
        .fetch_all(&state.db).await?;
    let messages = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "id": row.try_get::<i64,_>("id").unwrap_or_default(),
                "name": row.try_get::<String,_>("name").unwrap_or_default(),
                "phone": row.try_get::<String,_>("phone").unwrap_or_default(),
                "email": row.try_get::<String,_>("email").unwrap_or_default(),
                "message": row.try_get::<String,_>("message").unwrap_or_default(),
                "createdAt": row.try_get::<String,_>("created_at").unwrap_or_default(),
                "status": row.try_get::<String,_>("status").unwrap_or_else(|_| "new".to_owned()),
                "repliedAt": row.try_get::<String,_>("replied_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"messages":messages})))
}

pub async fn update_message(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<i64>,
    Json(input): Json<MessageStatusInput>,
) -> Result<Json<Value>, AppError> {
    if id <= 0 || !["read", "replied"].contains(&input.status.as_str()) {
        return Err(AppError::BadRequest("حالة الرسالة أو معرّفها غير صالح."));
    }
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let result = sqlx::query(
        "UPDATE messages SET status=?, replied_at=CASE WHEN ?='replied' THEN ? ELSE replied_at END WHERE id=?"
    ).bind(&input.status).bind(&input.status).bind(&now).bind(id).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("الرسالة غير موجودة."));
    }
    audit(
        &mut tx,
        &actor,
        "message_status_changed",
        &id.to_string(),
        &now,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true,"status":input.status})))
}

pub async fn delete_message(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("معرّف الرسالة غير صالح."));
    }
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let result = sqlx::query("DELETE FROM messages WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("الرسالة غير موجودة."));
    }
    audit(&mut tx, &actor, "message_deleted", &id.to_string(), &now).await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true})))
}

pub async fn newsletter(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query("SELECT id,email,created_at FROM newsletter ORDER BY id DESC")
        .fetch_all(&state.db)
        .await?;
    let subscribers = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "id": row.try_get::<i64,_>("id").unwrap_or_default(),
                "email": row.try_get::<String,_>("email").unwrap_or_default(),
                "createdAt": row.try_get::<String,_>("created_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"subscribers":subscribers})))
}

pub async fn delete_subscriber(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("معرّف المشترك غير صالح."));
    }
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let result = sqlx::query("DELETE FROM newsletter WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("المشترك غير موجود."));
    }
    audit(
        &mut tx,
        &actor,
        "newsletter_subscriber_deleted",
        &id.to_string(),
        &now,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true})))
}

pub async fn export_newsletter(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
) -> Result<Response, AppError> {
    let rows = sqlx::query("SELECT id,email,created_at FROM newsletter ORDER BY id DESC")
        .fetch_all(&state.db)
        .await?;
    let mut csv = String::from("id,email,created_at\r\n");
    for row in rows {
        let id: i64 = row.try_get("id")?;
        let email: String = row.try_get("email")?;
        let created: String = row.try_get("created_at")?;
        csv.push_str(&format!(
            "{id},{},{}\r\n",
            csv_cell(&email),
            csv_cell(&created)
        ));
    }
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"saja-newsletter.csv\""),
    );
    Ok(response)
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
