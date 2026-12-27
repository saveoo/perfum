use std::time::Duration;

use serde_json::Value;

/// Build the Arabic Telegram order alert without exposing any secret or personal
/// data to application logs. The message is capped below Telegram's text limit.
fn order_message(
    order_id: i64,
    name: &str,
    phone: &str,
    governorate: &str,
    total: i64,
    items: &[Value],
) -> String {
    let mut lines = vec![
        format!("طلب جديد #{order_id} — دار سَجَى"),
        format!("العميل: {name} ({phone})"),
        format!("المحافظة: {governorate}"),
        format!("الإجمالي: {total} ج.م"),
        "المنتجات:".to_owned(),
    ];
    for item in items {
        let product = item.get("name").and_then(Value::as_str).unwrap_or("منتج");
        let size = item.get("size").and_then(Value::as_i64).unwrap_or_default();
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

/// Best-effort background delivery with bounded retries. Order persistence never
/// depends on Telegram availability; failures are logged without customer details.
pub async fn notify_new_order(
    order_id: i64,
    name: String,
    phone: String,
    governorate: String,
    total: i64,
    items: Vec<Value>,
) {
    let token = std::env::var("TELEGRAM_BOT_TOKEN")
        .unwrap_or_default()
        .trim()
        .to_owned();
    let chat_id = std::env::var("TELEGRAM_CHAT_ID")
        .unwrap_or_default()
        .trim()
        .to_owned();
    if token.trim().is_empty() || chat_id.trim().is_empty() {
        return;
    }
    if token.len() > 256
        || chat_id.len() > 128
        || token.chars().any(|ch| matches!(ch, '/' | '?' | '#'))
    {
        tracing::error!("Telegram notification configuration is invalid");
        return;
    }
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            tracing::error!(%error, "could not initialize Telegram HTTP client");
            return;
        }
    };
    let message = order_message(order_id, &name, &phone, &governorate, total, &items);
    let endpoint = format!("https://api.telegram.org/bot{token}/sendMessage");
    for attempt in 0..3 {
        let response = client
            .post(&endpoint)
            .json(&serde_json::json!({"chat_id":chat_id,"text":message}))
            .send()
            .await;
        match response {
            Ok(response) if response.status().is_success() => return,
            Ok(response) => {
                tracing::warn!(status = %response.status(), attempt = attempt + 1, "Telegram order alert was rejected");
            }
            Err(error) => {
                tracing::warn!(
                    attempt = attempt + 1,
                    "Telegram order alert delivery failed"
                );
            }
        }
        if attempt < 2 {
            tokio::time::sleep(Duration::from_secs(1 + 2 * attempt)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::order_message;
    use serde_json::json;

    #[test]
    fn order_alert_contains_order_summary_and_item_lines() {
        let message = order_message(
            42,
            "عميل",
            "01012345678",
            "الجيزة",
            950,
            &[json!({"name":"عود سَجَى","size":50,"qty":2})],
        );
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
        let message = order_message(1, "عميل", "01012345678", "القاهرة", 1000, &items);
        assert!(message.chars().count() <= 3900);
    }
}
