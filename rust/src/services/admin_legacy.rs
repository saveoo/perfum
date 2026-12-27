use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::Row;

use crate::{error::AppError, routes::AppState, services::admin::AdminActor};

#[derive(Deserialize)]
pub struct AlertsQuery {
    after_id: Option<i64>,
}

pub async fn order_alerts(
    State(state): State<AppState>,
    Query(query): Query<AlertsQuery>,
) -> Result<Json<Value>, AppError> {
    let after_id = query.after_id.unwrap_or(0);
    if after_id < 0 {
        return Err(AppError::BadRequest("معرّف الطلب غير صالح."));
    }
    let row = sqlx::query(
        "SELECT COUNT(*) AS count, COALESCE(MAX(id), ?) AS latest FROM orders WHERE id > ?",
    )
    .bind(after_id)
    .bind(after_id)
    .fetch_one(&state.db)
    .await?;
    let rows = sqlx::query(
        "SELECT id,customer_name,total,created_at FROM orders WHERE id>? ORDER BY id DESC LIMIT 5",
    )
    .bind(after_id)
    .fetch_all(&state.db)
    .await?;
    let orders = rows
        .iter()
        .map(|r| {
            Ok(serde_json::json!({
                "id": r.try_get::<i64,_>("id")?,
                "name": r.try_get::<String,_>("customer_name")?,
                "total": r.try_get::<i64,_>("total")?,
                "createdAt": r.try_get::<String,_>("created_at")?
            }))
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok(Json(serde_json::json!({
        "count": row.try_get::<i64,_>("count")?,
        "latestId": row.try_get::<i64,_>("latest")?,
        "orders": orders
    })))
}

pub async fn auth_events(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT e.id,e.event_type,e.ip_address,e.user_agent,e.created_at,
                COALESCE(u.name,'—') AS user_name
         FROM auth_events e LEFT JOIN users u ON u.id=e.user_id
         ORDER BY e.id DESC LIMIT 200",
    )
    .fetch_all(&state.db)
    .await?;
    let events = rows
        .iter()
        .map(|r| {
            let event_type: String = r.try_get("event_type").unwrap_or_default();
            let label = match event_type.as_str() {
                "login_success" => "دخول ناجح",
                "login_failed" => "دخول فاشل",
                "register_success" => "إنشاء حساب",
                "register_failed" => "محاولة تسجيل فاشلة",
                "logout" => "تسجيل خروج",
                "admin_login_success" => "دخول إدارة ناجح",
                "admin_login_failed" => "دخول إدارة فاشل",
                "admin_logout" => "خروج إدارة",
                _ => event_type.as_str(),
            };
            serde_json::json!({
                "id": r.try_get::<i64,_>("id").unwrap_or_default(),
                "event": label,
                "user": r.try_get::<String,_>("user_name").unwrap_or_else(|_| "—".into()),
                "ip": r.try_get::<String,_>("ip_address").unwrap_or_default(),
                "device": r.try_get::<String,_>("user_agent").unwrap_or_default(),
                "createdAt": r.try_get::<String,_>("created_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"events":events})))
}

pub async fn audit_log(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT id,actor_name,actor_role,action,target,created_at
         FROM admin_audit_log ORDER BY id DESC LIMIT 300",
    )
    .fetch_all(&state.db)
    .await?;
    let events = rows
        .iter()
        .map(|r| {
            let role: String = r.try_get("actor_role").unwrap_or_default();
            let role_label = match role.as_str() {
                "owner" => "مالك المتجر",
                "manager" => "مدير",
                "orders" => "إدارة الطلبات",
                "catalog" => "إدارة المنتجات",
                "support" => "خدمة العملاء",
                "analyst" => "محلل",
                _ => role.as_str(),
            };
            serde_json::json!({
                "id": r.try_get::<i64,_>("id").unwrap_or_default(),
                "actor": r.try_get::<String,_>("actor_name").unwrap_or_default(),
                "role": role_label,
                "action": r.try_get::<String,_>("action").unwrap_or_default(),
                "target": r.try_get::<String,_>("target").unwrap_or_default(),
                "createdAt": r.try_get::<String,_>("created_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"events":events})))
}

pub async fn reviews(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT r.id,r.product_id,COALESCE(p.name,r.product_id) AS product_name,
                r.author,r.rating,r.comment,r.created_at
         FROM reviews r LEFT JOIN products p ON p.id=r.product_id ORDER BY r.id DESC",
    )
    .fetch_all(&state.db)
    .await?;
    let reviews = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.try_get::<i64,_>("id").unwrap_or_default(),
                "productId": r.try_get::<String,_>("product_id").unwrap_or_default(),
                "productName": r.try_get::<String,_>("product_name").unwrap_or_default(),
                "author": r.try_get::<String,_>("author").unwrap_or_default(),
                "rating": r.try_get::<i64,_>("rating").unwrap_or_default(),
                "comment": r.try_get::<String,_>("comment").unwrap_or_default(),
                "createdAt": r.try_get::<String,_>("created_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"reviews":reviews})))
}

pub async fn delete_review(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("معرّف التقييم غير صالح."));
    }
    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    let deleted = sqlx::query("DELETE FROM reviews WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound("التقييم غير موجود."));
    }
    sqlx::query(
        "INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at)
         VALUES(?,?,?,?,?,?)",
    )
    .bind(actor.user_id)
    .bind(&actor.name)
    .bind(&actor.role)
    .bind("review_deleted")
    .bind(id.to_string())
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"ok":true})))
}

const SETTING_KEYS: &[&str] = &[
    "brand_name",
    "brand_sub",
    "announcement",
    "hero_note",
    "hero_title",
    "hero_desc",
    "hero_image",
    "free_shipping_threshold",
    "shipping_fee",
    "whatsapp",
    "email",
    "footer_tagline",
];

pub async fn update_settings(
    State(state): State<AppState>,
    Extension(actor): Extension<AdminActor>,
    Json(input): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let object = input
        .as_object()
        .ok_or(AppError::BadRequest("بيانات الإعدادات غير صالحة."))?;
    let mut updates = Vec::<(String, String)>::new();
    for key in SETTING_KEYS {
        let Some(value) = object.get(*key) else {
            continue;
        };
        let value = match value {
            Value::String(s) => s.trim().to_owned(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => return Err(AppError::BadRequest("قيمة إعداد غير صالحة.")),
        };
        if value.chars().count() > 2000 {
            return Err(AppError::BadRequest("إحدى قيم الإعدادات أطول من المسموح."));
        }
        if *key == "free_shipping_threshold" || *key == "shipping_fee" {
            let amount = value.parse::<i64>().map_err(|_| {
                AppError::BadRequest("قيمة الشحن وحد الشحن المجاني يجب أن تكون رقماً.")
            })?;
            if !(0..=1_000_000).contains(&amount) {
                return Err(AppError::BadRequest(
                    "قيمة الشحن أو الحد المجاني خارج النطاق المسموح.",
                ));
            }
        }
        updates.push(((*key).to_owned(), value));
    }
    if updates.is_empty() {
        return Err(AppError::BadRequest("لا توجد بيانات صالحة للتحديث."));
    }

    let now = crate::services::orders::utc_now();
    let mut tx = state.db.begin().await?;
    for (key, value) in &updates {
        sqlx::query(
            "INSERT INTO settings(key,value) VALUES(?,?)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        )
        .bind(key)
        .bind(value)
        .execute(&mut *tx)
        .await?;
    }
    let mut settings = Map::new();
    let rows = sqlx::query("SELECT key,value FROM settings")
        .fetch_all(&mut *tx)
        .await?;
    for row in rows {
        let key: String = row.try_get("key")?;
        let value: String = row.try_get("value")?;
        settings.insert(key, Value::String(value));
    }
    sqlx::query(
        "INSERT INTO admin_audit_log(actor_user_id,actor_name,actor_role,action,target,created_at)
         VALUES(?,?,?,?,?,?)",
    )
    .bind(actor.user_id)
    .bind(&actor.name)
    .bind(&actor.role)
    .bind("store_settings_updated")
    .bind(
        updates
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(","),
    )
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(
        serde_json::json!({"ok":true,"settings":Value::Object(settings)}),
    ))
}


/// Read-only employee directory. Password hashes and TOTP secrets are never selected
/// or serialized; staff mutations remain a separate owner-approved migration.
pub async fn staff(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    let rows = sqlx::query(
        "SELECT id,username,display_name,role,totp_enabled,active,created_at
         FROM admin_users ORDER BY id DESC",
    )
    .fetch_all(&state.db)
    .await?;
    let staff = rows
        .iter()
        .map(|row| {
            let role: String = row.try_get("role").unwrap_or_default();
            let role_label = match role.as_str() {
                "manager" => "مدير",
                "orders" => "الطلبات",
                "catalog" => "المنتجات",
                "support" => "خدمة العملاء",
                "analyst" => "التقارير",
                "owner" => "مالك المتجر",
                _ => role.as_str(),
            };
            serde_json::json!({
                "id": row.try_get::<i64,_>("id").unwrap_or_default(),
                "username": row.try_get::<String,_>("username").unwrap_or_default(),
                "name": row.try_get::<String,_>("display_name").unwrap_or_default(),
                "role": role,
                "roleLabel": role_label,
                "twoFactorEnabled": row.try_get::<i64,_>("totp_enabled").unwrap_or(0) != 0,
                "active": row.try_get::<i64,_>("active").unwrap_or(0) != 0,
                "createdAt": row.try_get::<String,_>("created_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    let roles = [
        ("manager", "مدير"),
        ("orders", "الطلبات"),
        ("catalog", "المنتجات"),
        ("support", "خدمة العملاء"),
        ("analyst", "التقارير"),
    ]
    .into_iter()
    .map(|(id, label)| serde_json::json!({"id":id,"label":label}))
    .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"staff":staff,"roles":roles})))
}
