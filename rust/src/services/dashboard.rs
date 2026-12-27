use axum::{Extension, Json, extract::State};
use chrono::{Duration, SecondsFormat, Utc};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::BTreeMap;

use crate::{error::AppError, routes::AppState, services::admin::AdminActor};

const LOW_STOCK_THRESHOLD: i64 = 5;

pub async fn summary(
    State(state): State<AppState>,
    Extension(_actor): Extension<AdminActor>,
) -> Result<Json<Value>, AppError> {
    let now = Utc::now();
    let today = now.date_naive();
    let chart_start = today - Duration::days(13);
    let product_start = today - Duration::days(29);
    let days = (0..14)
        .map(|offset| {
            let date = chart_start + Duration::days(offset);
            (
                date.to_string(),
                json!({"date":date.to_string(),"revenue":0,"orders":0}),
            )
        })
        .collect::<BTreeMap<_, _>>();

    let totals = sqlx::query(
        "SELECT COUNT(*) AS orders_count,
         COALESCE(SUM(CASE WHEN status!='cancelled' THEN total ELSE 0 END),0) AS revenue,
         SUM(CASE WHEN status!='cancelled' THEN 1 ELSE 0 END) AS active_orders,
         SUM(CASE WHEN status IN ('new','confirmed') THEN 1 ELSE 0 END) AS pending_orders
         FROM orders",
    )
    .fetch_one(&state.db)
    .await?;
    let order_count: i64 = totals.try_get("orders_count")?;
    let lifetime_revenue: i64 = totals.try_get("revenue")?;
    let active_orders: i64 = totals
        .try_get::<Option<i64>, _>("active_orders")?
        .unwrap_or(0);
    let pending_orders: i64 = totals
        .try_get::<Option<i64>, _>("pending_orders")?
        .unwrap_or(0);

    let product_rows = sqlx::query(
        "SELECT created_at,total,status,items_json FROM orders WHERE julianday(created_at)>=julianday(?) ORDER BY julianday(created_at) ASC"
    ).bind(format!("{}T00:00:00+00:00",product_start))
     .fetch_all(&state.db).await?;
    let mut daily = days;
    let mut products = BTreeMap::<String, (String, i64, i64)>::new();
    for row in product_rows {
        let status: String = row.try_get("status")?;
        if status == "cancelled" {
            continue;
        }
        let created: String = row.try_get("created_at")?;
        let day = created.get(0..10).unwrap_or("").to_owned();
        if let Some(entry) = daily.get_mut(&day) {
            let revenue = row.try_get::<i64, _>("total").unwrap_or(0);
            entry["revenue"] = json!(entry["revenue"].as_i64().unwrap_or(0) + revenue);
            entry["orders"] = json!(entry["orders"].as_i64().unwrap_or(0) + 1);
        }
        let raw_items: String = row
            .try_get("items_json")
            .unwrap_or_else(|_| "[]".to_owned());
        let items: Value = serde_json::from_str(&raw_items).unwrap_or_else(|_| json!([]));
        if let Some(items) = items.as_array() {
            for item in items {
                let Some(object) = item.as_object() else {
                    continue;
                };
                let id = object
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if id.is_empty() {
                    continue;
                }
                let quantity = object.get("qty").and_then(Value::as_i64).unwrap_or(0);
                let unit = object.get("unitPrice").and_then(Value::as_i64).unwrap_or(0);
                let line = object
                    .get("lineTotal")
                    .and_then(Value::as_i64)
                    .unwrap_or_else(|| unit.saturating_mul(quantity));
                if quantity <= 0 || line < 0 {
                    continue;
                }
                let name = object
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_owned();
                let entry = products.entry(id.to_owned()).or_insert((name, 0, 0));
                entry.1 += quantity;
                entry.2 += line;
            }
        }
    }
    let daily_values = daily.into_values().collect::<Vec<_>>();
    let previous_days = daily_values.iter().take(7).cloned().collect::<Vec<_>>();
    let current_days = daily_values.iter().skip(7).cloned().collect::<Vec<_>>();
    let previous_revenue: i64 = previous_days
        .iter()
        .map(|d| d["revenue"].as_i64().unwrap_or(0))
        .sum();
    let weekly_revenue: i64 = current_days
        .iter()
        .map(|d| d["revenue"].as_i64().unwrap_or(0))
        .sum();
    let weekly_orders: i64 = current_days
        .iter()
        .map(|d| d["orders"].as_i64().unwrap_or(0))
        .sum();
    let revenue_delta = if previous_revenue >= 5 {
        Some(
            ((weekly_revenue - previous_revenue) as f64 / previous_revenue as f64 * 100.0 * 10.0)
                .round()
                / 10.0,
        )
    } else {
        None
    };

    let products_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&state.db)
        .await?;
    let low_stock_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products WHERE stock<=?")
        .bind(LOW_STOCK_THRESHOLD)
        .fetch_one(&state.db)
        .await?;
    let low_stock_rows = sqlx::query(
        "SELECT id,name,stock FROM products WHERE stock<=? ORDER BY stock ASC,name ASC LIMIT 8",
    )
    .bind(LOW_STOCK_THRESHOLD)
    .fetch_all(&state.db)
    .await?;
    let messages_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
        .fetch_one(&state.db)
        .await?;
    let newsletter_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM newsletter")
        .fetch_one(&state.db)
        .await?;
    let recent_rows = sqlx::query(
        "SELECT id,customer_name,total,status,created_at FROM orders WHERE status IN ('new','confirmed') ORDER BY id DESC LIMIT 6"
    ).fetch_all(&state.db).await?;

    let mut top_products = products.into_iter().map(|(id,(name,quantity,revenue))| {
        json!({"id":id,"name":name,"quantity":quantity,"revenue":revenue})
    }).collect::<Vec<_>>();
    top_products.sort_by(|a, b| {
        b["quantity"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&a["quantity"].as_i64().unwrap_or(0))
            .then_with(|| {
                b["revenue"]
                    .as_i64()
                    .unwrap_or(0)
                    .cmp(&a["revenue"].as_i64().unwrap_or(0))
            })
    });
    top_products.truncate(5);

    let low_stock_products = low_stock_rows
        .iter()
        .map(|row| {
            json!({
                "id":row.try_get::<String,_>("id").unwrap_or_default(),
                "name":row.try_get::<String,_>("name").unwrap_or_default(),
                "stock":row.try_get::<i64,_>("stock").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();
    let recent_orders = recent_rows
        .iter()
        .map(|row| {
            json!({
                "id":row.try_get::<i64,_>("id").unwrap_or_default(),
                "name":row.try_get::<String,_>("customer_name").unwrap_or_default(),
                "total":row.try_get::<i64,_>("total").unwrap_or_default(),
                "status":row.try_get::<String,_>("status").unwrap_or_default(),
                "createdAt":row.try_get::<String,_>("created_at").unwrap_or_default()
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ordersCount":order_count,
        "activeOrdersCount":active_orders,
        "revenue":lifetime_revenue,
        "averageOrderValue":if active_orders>0 {(lifetime_revenue as f64/active_orders as f64).round() as i64} else {0},
        "productsCount":products_count,
        "newsletterCount":newsletter_count,
        "messagesCount":messages_count,
        "pendingOrdersCount":pending_orders,
        "lowStockCount":low_stock_count,
        "lowStockThreshold":LOW_STOCK_THRESHOLD,
        "weeklyRevenue":weekly_revenue,
        "previousWeekRevenue":previous_revenue,
        "revenueChangePercent":revenue_delta,
        "weeklyOrders":weekly_orders,
        "weeklyAverageOrderValue":if weekly_orders>0 {(weekly_revenue as f64/weekly_orders as f64).round() as i64} else {0},
        "dailySales":current_days,
        "previousDailySales":previous_days,
        "topProducts":top_products,
        "lowStockProducts":low_stock_products,
        "recentOrders":recent_orders,
        "asOf":now.to_rfc3339_opts(SecondsFormat::Secs,false)
    })))
}
