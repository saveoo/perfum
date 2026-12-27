use axum::{
    Json,
    extract::{Query, State},
    http::HeaderMap,
};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::{error::AppError, routes::AppState, services::auth};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrderInput {
    name: String,
    phone: String,
    governorate: String,
    address: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    gift_message: String,
    #[serde(default)]
    is_gift: bool,
    #[serde(default)]
    coupon_code: String,
    items: Vec<CartItem>,
}
#[derive(Debug, Deserialize)]
pub struct CartItem {
    id: String,
    size: String,
    qty: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedOrder {
    order_id: i64,
    subtotal: i64,
    discount_code: String,
    discount_amount: i64,
    shipping_fee: i64,
    total: i64,
    status: &'static str,
}
#[derive(Debug, Deserialize)]
pub struct TrackQuery {
    id: String,
    phone: String,
}
#[derive(Debug, Serialize)]
pub struct TrackResponse {
    order: TrackedOrder,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedOrder {
    id: i64,
    name: String,
    governorate: String,
    items: serde_json::Value,
    subtotal: i64,
    discount_amount: i64,
    shipping_fee: i64,
    total: i64,
    status: String,
    created_at: String,
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateOrderInput>,
) -> Result<(axum::http::StatusCode, Json<CreatedOrder>), AppError> {
    let name = input.name.trim().to_owned();
    let phone = normalize_phone(&input.phone);
    let governorate = input.governorate.trim();
    let address = input.address.trim();
    let notes = input.notes.trim();
    let gift = input.gift_message.trim();
    let code = input.coupon_code.trim().to_uppercase();
    if name.chars().count() < 3 {
        return Err(AppError::BadRequest("اكتب الاسم الكامل."));
    }
    if !is_egyptian_mobile(&phone) {
        return Err(AppError::BadRequest(
            "اكتب رقم موبايل مصري صحيح (مثال: 01xxxxxxxxx).",
        ));
    }
    if governorate.is_empty() {
        return Err(AppError::BadRequest("اختر المحافظة."));
    }
    if address.chars().count() < 8 {
        return Err(AppError::BadRequest("اكتب العنوان بالتفصيل."));
    }
    if notes.chars().count() > 2000 || gift.chars().count() > 1000 {
        return Err(AppError::BadRequest(
            "الملاحظات أو رسالة الهدية أطول من المسموح.",
        ));
    }
    if input.items.is_empty() || input.items.len() > 100 {
        return Err(AppError::BadRequest(
            "السلة فارغة أو تحتوي على عدد غير صالح من المنتجات.",
        ));
    }

    let customer = auth::current_customer(&state.db, &headers).await?;
    let mut tx = state.db.begin().await?;
    let mut subtotal = 0_i64;
    let mut stock_needed = std::collections::BTreeMap::<String, i64>::new();
    let mut normalized = Vec::<serde_json::Value>::new();
    for item in &input.items {
        let pid = item.id.trim();
        if pid.is_empty()
            || !matches!(item.size.as_str(), "50" | "100")
            || !(1..=20).contains(&item.qty)
        {
            tx.rollback().await?;
            return Err(AppError::BadRequest("حجم أو كمية غير صالحة."));
        }
        *stock_needed.entry(pid.to_owned()).or_default() += item.qty;
    }
    for (pid, qty) in &stock_needed {
        let row=sqlx::query("SELECT id,name,price_50,price_100,stock FROM products WHERE id=? AND COALESCE(archived,0)=0")
            .bind(pid).fetch_optional(&mut *tx).await?;
        let Some(row) = row else {
            tx.rollback().await?;
            return Err(AppError::BadRequest("أحد المنتجات غير موجود أو غير متاح."));
        };
        let stock: i64 = row.try_get("stock")?;
        let product_name: String = row.try_get("name")?;
        if stock < *qty {
            tx.rollback().await?;
            return Err(AppError::BadRequest("المخزون غير كافٍ للكمية المطلوبة."));
        }
        for item in input.items.iter().filter(|x| x.id.trim() == pid) {
            let price: i64 = if item.size == "50" {
                row.try_get("price_50")?
            } else {
                row.try_get("price_100")?
            };
            let line = price
                .checked_mul(item.qty)
                .ok_or(AppError::BadRequest("قيمة الطلب أكبر من المسموح."))?;
            subtotal = subtotal
                .checked_add(line)
                .ok_or(AppError::BadRequest("قيمة الطلب أكبر من المسموح."))?;
            normalized.push(serde_json::json!({"id":pid,"name":product_name,"size":item.size.parse::<i64>().unwrap_or(50),"qty":item.qty,"unitPrice":price,"lineTotal":line}));
        }
    }
    let mut discount = 0_i64;
    let mut applied = String::new();
    if !code.is_empty() {
        // Acquire SQLite's writer reservation before reading usage count to prevent concurrent over-redemption.
        sqlx::query("UPDATE coupons SET active=active WHERE code=?")
            .bind(&code)
            .execute(&mut *tx)
            .await?;
        let coupon=sqlx::query("SELECT code,percent,active,expires_at,usage_limit FROM coupons WHERE code=? AND active=1")
            .bind(&code).fetch_optional(&mut *tx).await?;
        let used: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM orders WHERE discount_code=? AND status!='cancelled'",
        )
        .bind(&code)
        .fetch_one(&mut *tx)
        .await?;
        let Some(c) = coupon else {
            tx.rollback().await?;
            return Err(AppError::BadRequest(
                "كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام.",
            ));
        };
        let percent: i64 = c.try_get("percent")?;
        let expires: String = c.try_get("expires_at")?;
        let limit: i64 = c.try_get("usage_limit")?;
        let active: i64 = c.try_get("active")?;
        let expired = crate::services::coupons::is_expired(&expires);
        if active != 1 || !(1..=90).contains(&percent) || expired || (limit > 0 && used >= limit) {
            tx.rollback().await?;
            return Err(AppError::BadRequest(
                "كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام.",
            ));
        }
        applied = c.try_get("code")?;
        discount = (subtotal * percent + 50) / 100;
    }
    let settings = sqlx::query(
        "SELECT key,value FROM settings WHERE key IN ('free_shipping_threshold','shipping_fee')",
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut free = 800_i64;
    let mut shipping = 60_i64;
    for row in settings {
        let k: String = row.try_get("key")?;
        let v: String = row.try_get("value")?;
        if let Ok(n) = v.parse::<i64>() {
            if k == "free_shipping_threshold" {
                free = n.max(0)
            } else if k == "shipping_fee" {
                shipping = n.max(0)
            }
        }
    }
    let ship = if (subtotal - discount).max(0) >= free {
        0
    } else {
        shipping
    };
    let total = (subtotal - discount)
        .max(0)
        .checked_add(ship)
        .ok_or(AppError::BadRequest("قيمة الطلب أكبر من المسموح."))?;
    for (pid, qty) in stock_needed {
        let result = sqlx::query(
            "UPDATE products SET stock=stock-? WHERE id=? AND stock>=? AND COALESCE(archived,0)=0",
        )
        .bind(qty)
        .bind(pid)
        .bind(qty)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            tx.rollback().await?;
            return Err(AppError::Conflict(
                "تغير المخزون أثناء إتمام الطلب. حدّث السلة وحاول مجدداً.",
            ));
        }
    }
    let customer_name = customer
        .as_ref()
        .map(|c| c.name.as_str())
        .unwrap_or(name.as_str());
    let user_id = customer.as_ref().map(|c| c.id);
    let items_json = serde_json::to_string(&normalized)
        .map_err(|_| AppError::BadRequest("تعذّر قراءة محتويات السلة."))?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let result=sqlx::query("INSERT INTO orders (customer_name,phone,governorate,address,notes,gift_message,is_gift,items_json,subtotal,discount_code,discount_amount,shipping_fee,total,status,created_at,user_id) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,'new',?,?)")
        .bind(customer_name).bind(phone.clone()).bind(governorate).bind(address).bind(notes).bind(gift).bind(if input.is_gift {1_i64}else{0_i64})
        .bind(items_json).bind(subtotal).bind(&applied).bind(discount).bind(ship).bind(total).bind(&now).bind(user_id)
        .execute(&mut *tx).await?;
    let order_id = result.last_insert_rowid();
    let notification_name = customer_name.to_owned();
    let notification_phone = phone.clone();
    let notification_governorate = governorate.to_owned();
    let notification_items = normalized.clone();
    sqlx::query("INSERT INTO order_status_history(order_id,old_status,new_status,note,created_at) VALUES (?,'','new','تم إنشاء الطلب',?)")
        .bind(order_id).bind(now).execute(&mut *tx).await?;
    tx.commit().await?;
    tokio::spawn(async move {
        crate::services::notifications::notify_new_order(
            order_id,
            notification_name,
            notification_phone,
            notification_governorate,
            total,
            notification_items,
        )
        .await;
    });
    Ok((
        axum::http::StatusCode::CREATED,
        Json(CreatedOrder {
            order_id,
            subtotal,
            discount_code: applied,
            discount_amount: discount,
            shipping_fee: ship,
            total,
            status: "new",
        }),
    ))
}

pub async fn track(
    State(state): State<AppState>,
    Query(query): Query<TrackQuery>,
) -> Result<Json<TrackResponse>, AppError> {
    let id = query
        .id
        .trim()
        .trim_start_matches('#')
        .parse::<i64>()
        .map_err(|_| AppError::BadRequest("أدخل رقم طلب صحيح."))?;
    let phone = normalize_phone(&query.phone);
    if !is_egyptian_mobile(&phone) {
        return Err(AppError::BadRequest("أدخل رقم الموبايل المستخدم في الطلب."));
    }
    let row=sqlx::query("SELECT id,customer_name,governorate,items_json,subtotal,discount_amount,shipping_fee,total,status,created_at FROM orders WHERE id=? AND phone=?")
        .bind(id).bind(phone).fetch_optional(&state.db).await?.ok_or(AppError::NotFound("لم نجد طلباً مطابقاً لهذا الرقم والموبايل."))?;
    let items: String = row.try_get("items_json")?;
    Ok(Json(TrackResponse {
        order: TrackedOrder {
            id: row.try_get("id")?,
            name: row.try_get("customer_name")?,
            governorate: row.try_get("governorate")?,
            items: serde_json::from_str(&items).unwrap_or_else(|_| serde_json::json!([])),
            subtotal: row.try_get("subtotal")?,
            discount_amount: row.try_get("discount_amount").unwrap_or(0),
            shipping_fee: row.try_get("shipping_fee")?,
            total: row.try_get("total")?,
            status: row.try_get("status")?,
            created_at: row.try_get("created_at")?,
        },
    }))
}
pub fn normalize_phone(input: &str) -> String {
    input
        .chars()
        .filter_map(|c| {
            let n = c as u32;
            if (0x0660..=0x0669).contains(&n) {
                char::from_u32(n - 0x0660 + 48)
            } else if (0x06f0..=0x06f9).contains(&n) {
                char::from_u32(n - 0x06f0 + 48)
            } else if c == ' ' || c == '-' {
                None
            } else {
                Some(c)
            }
        })
        .collect()
}
pub fn is_egyptian_mobile(phone: &str) -> bool {
    let b = phone.as_bytes();
    b.len() == 11
        && b.starts_with(b"01")
        && matches!(b[2], b'0' | b'1' | b'2' | b'5')
        && b.iter().all(u8::is_ascii_digit)
}

pub fn utc_now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false)
}
