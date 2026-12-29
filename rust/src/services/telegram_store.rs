use std::time::Duration;

use serde_json::{Value, json};
use sqlx::{Row, SqlitePool};

const PAGE_SIZE: i64 = 6;
const DEFAULT_PUBLIC_URL: &str = "https://perfum.go.altare.global";

/// Telegram storefront entry point. It reads the live catalog from the same
/// SQLite pool as the website; checkout and order tracking stay on the
/// existing storefront so pricing, stock reservation, coupons and order
/// idempotency continue to have one authoritative implementation.
pub async fn run_store_bot(
    pool: SqlitePool,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) {
    if !enabled() {
        tracing::info!("Telegram storefront bot is disabled");
        return;
    }

    let token = std::env::var("TELEGRAM_BOT_TOKEN")
        .unwrap_or_default()
        .trim()
        .to_owned();
    if token.is_empty() {
        tracing::warn!("Telegram storefront bot is enabled but its token is missing");
        return;
    }

    let public_url = std::env::var("SAJA_PUBLIC_URL")
        .unwrap_or_else(|_| DEFAULT_PUBLIC_URL.to_owned())
        .trim_end_matches('/')
        .to_owned();
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(35))
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            tracing::error!(%error, "could not initialize Telegram storefront client");
            return;
        }
    };

    let mut offset = 0_i64;
    tracing::info!("Telegram storefront bot polling started");
    loop {
        if *shutdown.borrow() {
            break;
        }

        let endpoint = format!("https://api.telegram.org/bot{token}/getUpdates");
        let request = client
            .get(endpoint)
            .query(&[
                ("offset", offset.to_string()),
                ("timeout", "25".to_owned()),
                (
                    "allowed_updates",
                    "[\"message\",\"callback_query\"]".to_owned(),
                ),
            ])
            .send();

        let response = tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
                continue;
            }
            result = request => result,
        };

        let payload = match response {
            Ok(response) => match response.json::<Value>().await {
                Ok(payload) => payload,
                Err(error) => {
                    tracing::warn!(%error, "Telegram storefront returned invalid JSON");
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    continue;
                }
            },
            Err(error) => {
                tracing::warn!(%error, "Telegram storefront polling request failed");
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };

        if payload.get("ok").and_then(Value::as_bool) != Some(true) {
            tracing::warn!("Telegram storefront polling was rejected; check token and webhook configuration");
            tokio::time::sleep(Duration::from_secs(10)).await;
            continue;
        }

        let updates = payload
            .get("result")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for update in updates {
            if let Some(id) = update.get("update_id").and_then(Value::as_i64) {
                offset = id.saturating_add(1);
            }
            if let Some(message) = update.get("message") {
                let chat_id = message
                    .get("chat")
                    .and_then(|chat| chat.get("id"))
                    .and_then(Value::as_i64);
                let text = message.get("text").and_then(Value::as_str).unwrap_or("");
                if let Some(chat_id) = chat_id {
                    handle_message(&client, &token, &public_url, &pool, chat_id, text).await;
                }
            }
            if let Some(callback) = update.get("callback_query") {
                let callback_id = callback.get("id").and_then(Value::as_str).unwrap_or("");
                let chat_id = callback
                    .get("message")
                    .and_then(|message| message.get("chat"))
                    .and_then(|chat| chat.get("id"))
                    .and_then(Value::as_i64);
                let data = callback.get("data").and_then(Value::as_str).unwrap_or("");
                if !callback_id.is_empty() {
                    answer_callback(&client, &token, callback_id).await;
                }
                if let Some(chat_id) = chat_id {
                    if let Some(page) = data.strip_prefix("shop:").and_then(|v| v.parse::<i64>().ok()) {
                        send_catalog(&client, &token, &public_url, &pool, chat_id, page.max(0)).await;
                    }
                }
            }
        }
    }
    tracing::info!("Telegram storefront bot polling stopped");
}

fn enabled() -> bool {
    matches!(
        std::env::var("TELEGRAM_STORE_BOT_ENABLED")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

async fn handle_message(
    client: &reqwest::Client,
    token: &str,
    public_url: &str,
    pool: &SqlitePool,
    chat_id: i64,
    text: &str,
) {
    let command = text.split_whitespace().next().unwrap_or("").split('@').next().unwrap_or("");
    match command {
        "/start" | "/help" => send_welcome(client, token, public_url, chat_id).await,
        "/shop" | "/products" => send_catalog(client, token, public_url, pool, chat_id, 0).await,
        "/track" => {
            let keyboard = json!({"inline_keyboard":[[
                {"text":"تتبع الطلب على سَجَى","url":format!("{public_url}/track.html")}
            ]]});
            send_message(
                client,
                token,
                chat_id,
                "لمتابعة طلبك، افتح صفحة التتبع وأدخل رقم الطلب ورقم الهاتف المستخدم عند الشراء.",
                Some(keyboard),
            )
            .await;
        }
        "/contact" => {
            let keyboard = json!({"inline_keyboard":[[
                {"text":"التواصل مع سَجَى","url":format!("{public_url}/contact.html")}
            ]]});
            send_message(
                client,
                token,
                chat_id,
                "يسعدنا مساعدتك. استخدم صفحة التواصل الرسمية لمراسلة فريق سَجَى.",
                Some(keyboard),
            )
            .await;
        }
        _ => {
            if text.starts_with('/') {
                send_message(
                    client,
                    token,
                    chat_id,
                    "الأوامر المتاحة:\n/shop — تصفح العطور\n/track — تتبع طلب\n/contact — التواصل",
                    None,
                )
                .await;
            }
        }
    }
}

async fn send_welcome(
    client: &reqwest::Client,
    token: &str,
    public_url: &str,
    chat_id: i64,
) {
    let keyboard = json!({"inline_keyboard":[
        [{"text":"تصفح العطور","callback_data":"shop:0"}],
        [{"text":"زيارة المتجر الإلكتروني","url":format!("{public_url}/shop.html")}],
        [
            {"text":"تتبع طلب","url":format!("{public_url}/track.html")},
            {"text":"تواصل معنا","url":format!("{public_url}/contact.html")}
        ]
    ]});
    send_message(
        client,
        token,
        chat_id,
        "أهلًا بك في سَجَى للعطور 🌿\n\nاكتشف مجموعتنا، تصفح تفاصيل العطور وأسعارها، ثم أكمل الشراء بأمان عبر متجرنا الرسمي.\n\nاختر ما تريد من القائمة:",
        Some(keyboard),
    )
    .await;
}

async fn send_catalog(
    client: &reqwest::Client,
    token: &str,
    public_url: &str,
    pool: &SqlitePool,
    chat_id: i64,
    page: i64,
) {
    let count = match sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM products WHERE COALESCE(archived,0)=0",
    )
    .fetch_one(pool)
    .await
    {
        Ok(count) => count,
        Err(error) => {
            tracing::error!(%error, "Telegram storefront could not count products");
            send_message(client, token, chat_id, "تعذّر تحميل المنتجات الآن. حاول مرة أخرى بعد قليل.", None).await;
            return;
        }
    };

    let pages = ((count + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    let page = page.min(pages - 1);
    let rows = match sqlx::query(
        "SELECT id,name,category,price_50,price_100,stock
         FROM products
         WHERE COALESCE(archived,0)=0
         ORDER BY featured DESC,name COLLATE NOCASE
         LIMIT ? OFFSET ?",
    )
    .bind(PAGE_SIZE)
    .bind(page * PAGE_SIZE)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows,
        Err(error) => {
            tracing::error!(%error, "Telegram storefront could not load products");
            send_message(client, token, chat_id, "تعذّر تحميل المنتجات الآن. حاول مرة أخرى بعد قليل.", None).await;
            return;
        }
    };

    if rows.is_empty() {
        send_message(client, token, chat_id, "لا توجد منتجات معروضة حاليًا.", None).await;
        return;
    }

    let mut lines = vec![format!("عطور سَجَى — الصفحة {} من {}", page + 1, pages), String::new()];
    let mut buttons = Vec::<Value>::new();
    for row in rows {
        let id: String = row.try_get("id").unwrap_or_default();
        let name: String = row.try_get("name").unwrap_or_else(|_| "عطر".to_owned());
        let category: String = row.try_get("category").unwrap_or_default();
        let price_50: i64 = row.try_get("price_50").unwrap_or(0);
        let price_100: i64 = row.try_get("price_100").unwrap_or(0);
        let stock: i64 = row.try_get("stock").unwrap_or(0);
        let price_text = match (price_50 > 0, price_100 > 0) {
            (true, true) => format!("50 مل: {price_50} ج.م | 100 مل: {price_100} ج.م"),
            (true, false) => format!("50 مل: {price_50} ج.م"),
            (false, true) => format!("100 مل: {price_100} ج.م"),
            (false, false) => "السعر يُحدّد عند التواصل".to_owned(),
        };
        let availability = if stock > 0 { "متاح" } else { "غير متاح حاليًا" };
        lines.push(format!("• {name}\n{category}\n{price_text}\nالحالة: {availability}"));
        let encoded_id = percent_encode(&id);
        buttons.push(json!([{
            "text":format!("عرض {name}"),
            "url":format!("{public_url}/product.html?id={encoded_id}")
        }]));
    }

    let mut navigation = Vec::<Value>::new();
    if page > 0 {
        navigation.push(json!({"text":"السابق","callback_data":format!("shop:{}", page - 1)}));
    }
    if page + 1 < pages {
        navigation.push(json!({"text":"التالي","callback_data":format!("shop:{}", page + 1)}));
    }
    if !navigation.is_empty() {
        buttons.push(Value::Array(navigation));
    }
    buttons.push(json!([{"text":"فتح المتجر وإتمام الشراء","url":format!("{public_url}/shop.html")}]));
    let keyboard = json!({"inline_keyboard":buttons});
    send_message(client, token, chat_id, &lines.join("\n\n"), Some(keyboard)).await;
}

fn percent_encode(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

async fn send_message(
    client: &reqwest::Client,
    token: &str,
    chat_id: i64,
    text: &str,
    reply_markup: Option<Value>,
) {
    let endpoint = format!("https://api.telegram.org/bot{token}/sendMessage");
    let mut body = json!({"chat_id":chat_id,"text":text,"disable_web_page_preview":true});
    if let Some(markup) = reply_markup {
        body["reply_markup"] = markup;
    }
    match client.post(endpoint).json(&body).send().await {
        Ok(response) if response.status().is_success() => {}
        Ok(response) => tracing::warn!(status = %response.status(), "Telegram storefront message was rejected"),
        Err(error) => tracing::warn!(%error, "Telegram storefront could not send a message"),
    }
}

async fn answer_callback(client: &reqwest::Client, token: &str, callback_id: &str) {
    let endpoint = format!("https://api.telegram.org/bot{token}/answerCallbackQuery");
    if let Err(error) = client
        .post(endpoint)
        .json(&json!({"callback_query_id":callback_id}))
        .send()
        .await
    {
        tracing::warn!(%error, "Telegram storefront could not acknowledge callback");
    }
}

#[cfg(test)]
mod tests {
    use super::{PAGE_SIZE, percent_encode};

    #[test]
    fn catalog_page_size_is_small_enough_for_telegram_messages() {
        assert_eq!(PAGE_SIZE, 6);
    }

    #[test]
    fn product_ids_are_safely_encoded_for_product_links() {
        assert_eq!(percent_encode("oud-rose_50"), "oud-rose_50");
        assert_eq!(percent_encode("عود ورد"), "%D8%B9%D9%88%D8%AF%20%D9%88%D8%B1%D8%AF");
    }
}
