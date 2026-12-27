use std::time::Duration;

use chrono::{SecondsFormat, Utc};
use serde_json::Value;
use sqlx::{Row, SqlitePool};

struct OrderAlert<'a> {
    order_id: i64,
    name: &'a str,
    phone: &'a str,
    governorate: &'a str,
    total: i64,
    items: &'a [Value],
}

/// Build the Arabic Telegram order alert without exposing secrets or personal
/// data to application logs. The message is capped below Telegram's text limit.
fn order_message(alert: &OrderAlert<'_>) -> String {
    let mut lines = vec![
        format!("طلب جديد #{} — دار سَجَى", alert.order_id),
        format!("العميل: {} ({})", alert.name, alert.phone),
        format!("المحافظة: {}", alert.governorate),
        format!("الإجمالي: {} ج.م", alert.total),
        "المنتجات:".to_owned(),
    ];
    for item in alert.items {
        let product = item.get("name").and_then(Value::as_str).unwrap_or("منتج");
        let size = item
            .get("size")
            .and_then(Value::as_i64)
            .or_else(|| {
                item.get("size")
                    .and_then(Value::as_str)
                    .and_then(|value| value.parse().ok())
            })
            .unwrap_or_default();
        let quantity = item.get("qty").and_then(Value::as_i64).unwrap_or_default();
        lines.push(format!("- {product} ({size} مل × {quantity})"));
    }
    let mut message = lines.join("\n");
    if message.chars().count() > 3900 {
        message = message.chars().take(3890).collect::<String>();
        message.push_str("\n…");
    }
    message
}

/// Process at most one durable notification per call. The order and its outbox
/// row are committed together; delivery is at-least-once because Telegram does
/// not expose an idempotency key for sendMessage.
pub async fn process_outbox(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let token = std::env::var("TELEGRAM_BOT_TOKEN")
        .unwrap_or_default()
        .trim()
        .to_owned();
    let chat_id = std::env::var("TELEGRAM_CHAT_ID")
        .unwrap_or_default()
        .trim()
        .to_owned();
    if token.is_empty() || chat_id.is_empty() {
        return Ok(());
    }

    process_outbox_with_endpoint(
        pool,
        &token,
        &chat_id,
        "https://api.telegram.org",
        Duration::from_secs(8),
        Duration::from_secs(1),
    )
    .await
}

async fn process_outbox_with_endpoint(
    pool: &SqlitePool,
    token: &str,
    chat_id: &str,
    api_base: &str,
    request_timeout: Duration,
    retry_delay: Duration,
) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let stale_before =
        (Utc::now() - chrono::Duration::minutes(5)).to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut tx = pool.begin().await?;

    // A worker that crashed after claiming a row leaves it recoverable after
    // five minutes. A single active Rust writer is required for this SQLite DB.
    let row = sqlx::query(
        "SELECT id,order_id,attempts FROM order_notification_outbox
         WHERE (status='pending' AND next_attempt_at<=?)
            OR (status='processing' AND locked_at<=?)
         ORDER BY id LIMIT 1",
    )
    .bind(&now)
    .bind(&stale_before)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(row) = row else {
        tx.commit().await?;
        return Ok(());
    };
    let outbox_id: i64 = row.try_get("id")?;
    let order_id: i64 = row.try_get("order_id")?;
    let previous_attempts: i64 = row.try_get("attempts")?;
    let attempts = previous_attempts + 1;

    sqlx::query(
        "UPDATE order_notification_outbox
         SET status='processing',attempts=?,locked_at=?,last_error=''
         WHERE id=?",
    )
    .bind(attempts)
    .bind(&now)
    .bind(outbox_id)
    .execute(&mut *tx)
    .await?;

    let order = sqlx::query(
        "SELECT customer_name,phone,governorate,total,items_json FROM orders WHERE id=?",
    )
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(order) = order else {
        sqlx::query(
            "UPDATE order_notification_outbox
             SET status='failed',locked_at='',last_error='order_not_found'
             WHERE id=?",
        )
        .bind(outbox_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(());
    };

    let name: String = order.try_get("customer_name")?;
    let phone: String = order.try_get("phone")?;
    let governorate: String = order.try_get("governorate")?;
    let total: i64 = order.try_get("total")?;
    let items_json: String = order.try_get("items_json")?;
    let items: Vec<Value> = serde_json::from_str(&items_json).unwrap_or_default();
    tx.commit().await?;

    let alert = OrderAlert {
        order_id,
        name: &name,
        phone: &phone,
        governorate: &governorate,
        total,
        items: &items,
    };
    let sent = send_order_alert(api_base, token, chat_id, &alert, request_timeout, retry_delay).await;

    let finished_at = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    if sent {
        sqlx::query(
            "UPDATE order_notification_outbox
             SET status='sent',sent_at=?,locked_at='',last_error=''
             WHERE id=?",
        )
        .bind(finished_at)
        .bind(outbox_id)
        .execute(pool)
        .await?;
    } else if attempts >= 8 {
        sqlx::query(
            "UPDATE order_notification_outbox
             SET status='failed',locked_at='',last_error='telegram_delivery_failed'
             WHERE id=?",
        )
        .bind(outbox_id)
        .execute(pool)
        .await?;
        tracing::error!(
            order_id,
            attempts,
            "Telegram order notification exhausted retries"
        );
    } else {
        let exponent = attempts.saturating_sub(1).min(8) as u32;
        let backoff_seconds = (15_i64 * (1_i64 << exponent)).min(3600);
        let next_attempt = (Utc::now() + chrono::Duration::seconds(backoff_seconds))
            .to_rfc3339_opts(SecondsFormat::Secs, false);
        sqlx::query(
            "UPDATE order_notification_outbox
             SET status='pending',next_attempt_at=?,locked_at='',
                 last_error='telegram_delivery_failed'
             WHERE id=?",
        )
        .bind(next_attempt)
        .bind(outbox_id)
        .execute(pool)
        .await?;
        tracing::warn!(
            order_id,
            attempts,
            backoff_seconds,
            "Telegram order notification scheduled for retry"
        );
    }

    Ok(())
}

}
async fn send_order_alert(
    api_base: &str,
    token: &str,
    chat_id: &str,
    alert: &OrderAlert<'_>,
    request_timeout: Duration,
    retry_delay: Duration,
) -> bool {
    if token.len() > 256
        || chat_id.len() > 128
        || token.chars().any(|ch| matches!(ch, '/' | '?' | '#'))
    {
        tracing::error!("Telegram notification configuration is invalid");
        return false;
    }
    let client = match reqwest::Client::builder()
        .timeout(request_timeout)
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            tracing::error!(%error, "could not initialize Telegram HTTP client");
            return false;
        }
    };
    let message = order_message(alert);
    let endpoint = format!("{}/bot{token}/sendMessage", api_base.trim_end_matches('/'));
    for attempt in 0..3 {
        let response = client
            .post(&endpoint)
            .json(&serde_json::json!({"chat_id":chat_id,"text":message}))
            .send()
            .await;
        match response {
            Ok(response) if response.status().is_success() => {
                match response.json::<Value>().await {
                    Ok(payload) if payload.get("ok").and_then(Value::as_bool) == Some(true) => {
                        return true;
                    }
                    _ => tracing::warn!(
                        attempt = attempt + 1,
                        "Telegram API did not confirm order alert"
                    ),
                }
            }
            Ok(response) => {
                tracing::warn!(status = %response.status(), attempt = attempt + 1, "Telegram order alert was rejected");
            }
            Err(_) => {
                tracing::warn!(
                    attempt = attempt + 1,
                    "Telegram order alert delivery failed"
                );
            }
        }
        if attempt < 2 {
            tokio::time::sleep(retry_delay * (1 + 2 * attempt as u32)).await;
        }
    }
    false
}

/// Poll the durable queue. The database row survives process restarts.
pub async fn run_outbox(pool: SqlitePool) {
    let mut interval = tokio::time::interval(Duration::from_secs(15));
    loop {
        interval.tick().await;
        if let Err(error) = process_outbox(&pool).await {
            tracing::error!(%error, "order notification outbox worker failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OrderAlert, order_message};
    use serde_json::json;

    #[test]
    fn order_alert_contains_order_summary_and_item_lines() {
        let items = [json!({"name":"عود سَجَى","size":"50","qty":2})];
        let message = order_message(&OrderAlert {
            order_id: 42,
            name: "عميل",
            phone: "01012345678",
            governorate: "الجيزة",
            total: 950,
            items: &items,
        });
        assert!(message.contains("طلب جديد #42"));
        assert!(message.contains("العميل: عميل"));
        assert!(message.contains("الإجمالي: 950 ج.م"));
        assert!(message.contains("عود سَجَى (50 مل × 2)"));
    }

    #[test]
    fn order_alert_is_bounded_for_large_carts() {
        let items = (0..200)
            .map(|i| json!({"name":format!("عطر طويل {i}"),"size":100,"qty":20}))
            .collect::<Vec<_>>();
        let message = order_message(&OrderAlert {
            order_id: 1,
            name: "عميل",
            phone: "01012345678",
            governorate: "القاهرة",
            total: 1000,
            items: &items,
        });
        assert!(message.chars().count() <= 3900);
    }
}
