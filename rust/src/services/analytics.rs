use crate::{error::AppError, routes::AppState};
use axum::{Json, extract::State, http::HeaderMap};
use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};
use chrono_tz::Africa::Cairo;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    visitor_id: String,
    path: String,
    #[serde(rename = "type", default = "default_event")]
    event_type: String,
}
fn default_event() -> String {
    "pageview".to_owned()
}
pub async fn event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<EventInput>,
) -> Result<(axum::http::StatusCode, Json<serde_json::Value>), AppError> {
    if !analytics_enabled() {
        return Err(AppError::NotFound("القياس غير مفعّل."));
    }
    if headers.contains_key("authorization") {
        return Ok((
            axum::http::StatusCode::OK,
            Json(serde_json::json!({"ok":true})),
        ));
    }
    let agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ["bot", "crawler", "spider", "slurp", "headless", "preview"]
        .iter()
        .any(|m| agent.contains(m))
    {
        return Ok((
            axum::http::StatusCode::OK,
            Json(serde_json::json!({"ok":true})),
        ));
    }
    if !valid_uuid(&input.visitor_id) {
        return Err(AppError::BadRequest("معرّف المتصفح غير صالح."));
    }
    if !input.path.starts_with('/')
        || input.path.contains('?')
        || input.path.contains('#')
        || input.path.len() > 200
        || input.path.starts_with("/api/")
        || input.path.starts_with("/admin")
        || input.path.starts_with("/.")
    {
        return Ok((
            axum::http::StatusCode::NO_CONTENT,
            Json(serde_json::json!({"ok":true})),
        ));
    }
    if input.event_type != "pageview" && input.event_type != "heartbeat" {
        return Err(AppError::BadRequest("نوع الحدث غير صالح."));
    }
    let hash = hex::encode(Sha256::digest(input.visitor_id.as_bytes()));
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    sqlx::query("INSERT OR IGNORE INTO analytics_meta(id,start_date) VALUES(1,?)")
        .bind(Utc::now().with_timezone(&Cairo).date_naive().to_string())
        .execute(&state.db)
        .await?;
    sqlx::query(
        "INSERT INTO analytics_events(visitor_hash,path,event_type,created_at) VALUES(?,?,?,?)",
    )
    .bind(hash)
    .bind(input.path)
    .bind(input.event_type)
    .bind(now)
    .execute(&state.db)
    .await?;
    cleanup(&state.db).await?;
    Ok((
        axum::http::StatusCode::ACCEPTED,
        Json(serde_json::json!({"ok":true})),
    ))
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    views: i64,
    browsers: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analytics {
    enabled: bool,
    start_date: Option<String>,
    online_browsers: i64,
    daily: Vec<Day>,
}
pub async fn admin_summary(State(state): State<AppState>) -> Result<Json<Analytics>, AppError> {
    if !analytics_enabled() {
        return Ok(Json(Analytics {
            enabled: false,
            start_date: None,
            online_browsers: 0,
            daily: vec![],
        }));
    }
    cleanup(&state.db).await?;
    let start: Option<String> =
        sqlx::query_scalar("SELECT start_date FROM analytics_meta WHERE id=1")
            .fetch_optional(&state.db)
            .await?;
    let online_cutoff =
        (Utc::now() - Duration::seconds(90)).to_rfc3339_opts(SecondsFormat::Secs, false);
    let online:i64=sqlx::query_scalar("SELECT COUNT(DISTINCT visitor_hash) FROM analytics_events WHERE event_type='heartbeat' AND created_at>=?").bind(online_cutoff).fetch_one(&state.db).await?;
    let from_day = Utc::now().with_timezone(&Cairo).date_naive() - Duration::days(29);
    let from = from_day.to_string();
    let stored = sqlx::query(
        "SELECT cairo_date,page_views,browsers FROM analytics_daily WHERE cairo_date>=?",
    )
    .bind(&from)
    .fetch_all(&state.db)
    .await?;
    let mut days = std::collections::BTreeMap::<String, Day>::new();
    for r in stored {
        let d: String = r.try_get("cairo_date")?;
        days.insert(
            d.clone(),
            Day {
                date: d,
                views: r.try_get("page_views")?,
                browsers: r.try_get("browsers")?,
            },
        );
    }
    let cutoff = cairo_midnight_utc(from_day).to_rfc3339();
    let recent = sqlx::query(
        "SELECT visitor_hash,event_type,created_at FROM analytics_events WHERE created_at>=?",
    )
    .bind(cutoff)
    .fetch_all(&state.db)
    .await?;
    let mut visitors =
        std::collections::BTreeMap::<String, std::collections::HashSet<String>>::new();
    for r in recent {
        let kind: String = r.try_get("event_type")?;
        if kind != "pageview" {
            continue;
        }
        let stamp: String = r.try_get("created_at")?;
        let day = DateTime::parse_from_rfc3339(&stamp)
            .map(|d| d.with_timezone(&Cairo).date_naive().to_string())
            .unwrap_or_default();
        let hash: String = r.try_get("visitor_hash")?;
        let e = days.entry(day.clone()).or_insert(Day {
            date: day.clone(),
            views: 0,
            browsers: 0,
        });
        e.views += 1;
        visitors.entry(day).or_default().insert(hash);
    }
    for (day, set) in visitors {
        if let Some(row) = days.get_mut(&day) {
            row.browsers += set.len() as i64;
        }
    }
    Ok(Json(Analytics {
        enabled: true,
        start_date: start,
        online_browsers: online,
        daily: days.into_values().collect(),
    }))
}
fn cairo_midnight_utc(day: chrono::NaiveDate) -> DateTime<Utc> {
    let local_midnight = day.and_hms_opt(0, 0, 0).expect("valid local midnight");
    Cairo
        .from_local_datetime(&local_midnight)
        .earliest()
        .map(|local| local.with_timezone(&Utc))
        .unwrap_or_else(|| Utc.from_utc_datetime(&local_midnight))
}

async fn cleanup(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    let today = Utc::now().with_timezone(&Cairo).date_naive();
    let cutoff_day = today - Duration::days(90);
    let cutoff = cairo_midnight_utc(cutoff_day).to_rfc3339();

    // Acquire SQLite's single-writer reservation before reading expired rows.
    // Otherwise two concurrent cleanups could both aggregate the same events.
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT OR IGNORE INTO analytics_meta(id,start_date) VALUES(1,?)")
        .bind(today.to_string())
        .execute(&mut *tx)
        .await?;
    let rows = sqlx::query(
        "SELECT visitor_hash,event_type,created_at FROM analytics_events WHERE created_at<?",
    )
    .bind(&cutoff)
    .fetch_all(&mut *tx)
    .await?;
    if rows.is_empty() {
        tx.commit().await?;
        return Ok(());
    }

    let mut buckets =
        std::collections::BTreeMap::<String, (i64, std::collections::HashSet<String>)>::new();
    for row in rows {
        let kind: String = row.try_get("event_type")?;
        let stamp: String = row.try_get("created_at")?;
        let hash: String = row.try_get("visitor_hash")?;
        let day = DateTime::parse_from_rfc3339(&stamp)
            .map(|d| d.with_timezone(&Cairo).date_naive().to_string())
            .unwrap_or_default();
        let bucket = buckets.entry(day).or_default();
        if kind == "pageview" {
            bucket.0 += 1;
            bucket.1.insert(hash);
        }
    }
    for (day, (views, visitors)) in buckets {
        sqlx::query(
            "INSERT INTO analytics_daily(cairo_date,page_views,browsers) VALUES(?,?,?)
             ON CONFLICT(cairo_date) DO UPDATE SET
             page_views=page_views+excluded.page_views,
             browsers=browsers+excluded.browsers",
        )
        .bind(day)
        .bind(views)
        .bind(visitors.len() as i64)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM analytics_events WHERE created_at<?")
        .bind(cutoff)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

fn analytics_enabled() -> bool {
    std::env::var("SAJA_ANALYTICS_ENABLED")
        .map(|v| {
            !matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            )
        })
        .unwrap_or(true)
}
fn valid_uuid(v: &str) -> bool {
    v.len() == 36
        && v.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

/// Periodic, restart-safe maintenance for analytics and expired authentication state.
/// Aggregation is idempotent because old event rows are removed in the same transaction
/// that writes their daily totals.
pub async fn run_maintenance(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    cleanup(pool).await?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, false);
    let auth_cutoff =
        (Utc::now() - Duration::days(180)).to_rfc3339_opts(SecondsFormat::Secs, false);
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM customer_sessions WHERE expires_at <= ?")
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM admin_sessions WHERE expires_at = '' OR expires_at <= ?")
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM auth_events WHERE created_at < ?")
        .bind(auth_cutoff)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod maintenance_tests {
    use super::cleanup;
    use chrono::{Duration, Utc};
    use sqlx::sqlite::SqlitePoolOptions;

    async fn fixture() -> sqlx::SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        for sql in [
            "CREATE TABLE analytics_meta(id INTEGER PRIMARY KEY,start_date TEXT NOT NULL,last_cleanup_date TEXT)",
            "CREATE TABLE analytics_events(id INTEGER PRIMARY KEY,visitor_hash TEXT NOT NULL,path TEXT NOT NULL,event_type TEXT NOT NULL,created_at TEXT NOT NULL)",
            "CREATE TABLE analytics_daily(cairo_date TEXT PRIMARY KEY,page_views INTEGER NOT NULL,browsers INTEGER NOT NULL)",
            "CREATE TABLE customer_sessions(token_hash TEXT PRIMARY KEY,expires_at TEXT NOT NULL)",
            "CREATE TABLE admin_sessions(token TEXT PRIMARY KEY,expires_at TEXT NOT NULL)",
            "CREATE TABLE auth_events(id INTEGER PRIMARY KEY,created_at TEXT NOT NULL)",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        let old = (Utc::now() - Duration::days(100)).to_rfc3339();
        sqlx::query("INSERT INTO analytics_events(visitor_hash,path,event_type,created_at) VALUES('visitor-a','/','pageview',?),('visitor-a','/shop','pageview',?),('visitor-b','/','heartbeat',?)")
            .bind(&old).bind(&old).bind(&old).execute(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn cleanup_is_idempotent_and_aggregates_unique_visitors() {
        let pool = fixture().await;
        cleanup(&pool).await.unwrap();
        cleanup(&pool).await.unwrap();
        let views: i64 = sqlx::query_scalar("SELECT SUM(page_views) FROM analytics_daily")
            .fetch_one(&pool)
            .await
            .unwrap();
        let visitors: i64 = sqlx::query_scalar("SELECT SUM(browsers) FROM analytics_daily")
            .fetch_one(&pool)
            .await
            .unwrap();
        let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM analytics_events")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(views, 2);
        assert_eq!(visitors, 1);
        assert_eq!(remaining, 0);
    }

    #[tokio::test]
    async fn concurrent_cleanup_does_not_double_count_old_events() {
        let pool = fixture().await;
        let (left, right) = tokio::join!(cleanup(&pool), cleanup(&pool));
        left.unwrap();
        right.unwrap();
        let views: i64 = sqlx::query_scalar("SELECT SUM(page_views) FROM analytics_daily")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(views, 2);
    }
}

#[cfg(test)]
mod session_retention_tests {
    use super::run_maintenance;
    use chrono::{Duration, Utc};
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn maintenance_removes_expired_sessions_and_old_auth_events_only() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        for sql in [
            "CREATE TABLE analytics_meta(id INTEGER PRIMARY KEY,start_date TEXT NOT NULL,last_cleanup_date TEXT)",
            "CREATE TABLE analytics_events(id INTEGER PRIMARY KEY,visitor_hash TEXT NOT NULL,path TEXT NOT NULL,event_type TEXT NOT NULL,created_at TEXT NOT NULL)",
            "CREATE TABLE analytics_daily(cairo_date TEXT PRIMARY KEY,page_views INTEGER NOT NULL,browsers INTEGER NOT NULL)",
            "CREATE TABLE customer_sessions(token_hash TEXT PRIMARY KEY,expires_at TEXT NOT NULL)",
            "CREATE TABLE admin_sessions(token TEXT PRIMARY KEY,expires_at TEXT NOT NULL)",
            "CREATE TABLE auth_events(id INTEGER PRIMARY KEY,created_at TEXT NOT NULL)",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        let now = Utc::now().to_rfc3339();
        let old = (Utc::now() - Duration::days(200)).to_rfc3339();
        sqlx::query(
            "INSERT INTO customer_sessions VALUES('expired','2000-01-01'),('active','2099-01-01')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO admin_sessions VALUES('expired',''),('active','2099-01-01')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO auth_events VALUES(1,?),(2,?)")
            .bind(&old)
            .bind(&now)
            .execute(&pool)
            .await
            .unwrap();

        run_maintenance(&pool).await.unwrap();

        let customer_sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM customer_sessions")
            .fetch_one(&pool)
            .await
            .unwrap();
        let admin_sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_sessions")
            .fetch_one(&pool)
            .await
            .unwrap();
        let auth_events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_events")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(customer_sessions, 1);
        assert_eq!(admin_sessions, 1);
        assert_eq!(auth_events, 1);
    }
}


#[cfg(test)]
mod cairo_timezone_tests {
    use super::cairo_midnight_utc;
    use chrono::NaiveDate;

    #[test]
    fn cairo_cutoff_tracks_winter_and_summer_utc_offsets() {
        let winter = cairo_midnight_utc(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap());
        let summer = cairo_midnight_utc(NaiveDate::from_ymd_opt(2026, 7, 1).unwrap());
        assert_eq!(winter.to_rfc3339(), "2026-01-14T22:00:00+00:00");
        assert_eq!(summer.to_rfc3339(), "2026-06-30T21:00:00+00:00");
    }
}
