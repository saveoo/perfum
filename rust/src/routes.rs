use std::path::Path;

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use sqlx::SqlitePool;
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::{
    error::AppError,
    services::{analytics, auth, communication, coupons, orders, products, reviews, settings},
};

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
}

#[derive(Serialize)]
struct ReadyResponse {
    status: &'static str,
    database: &'static str,
}

pub fn router(state: AppState, static_dir: &Path) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/ready", get(ready))
        .route("/api/auth/me", get(auth::me))
        .route("/api/account/orders", get(auth::account_orders))
        .route("/api/account/security-events", get(auth::security_events))
        .route("/api/auth/register", axum::routing::post(auth::register))
        .route("/api/auth/login", axum::routing::post(auth::login))
        .route("/api/auth/logout", axum::routing::post(auth::logout))
        // Keep the existing public API paths and response contract.
        .route("/api/products", get(products::list_public))
        .route("/api/settings", get(settings::get_public))
        .route("/api/orders/track", get(orders::track))
        .route("/api/orders", axum::routing::post(orders::create))
        .route(
            "/api/analytics/event",
            axum::routing::post(analytics::event),
        )
        .route(
            "/api/products/{id}/reviews",
            get(reviews::list).post(reviews::create),
        )
        .route(
            "/api/coupons/validate",
            axum::routing::post(coupons::validate),
        )
        .route("/api/contact", axum::routing::post(communication::contact))
        .route(
            "/api/newsletter",
            axum::routing::post(communication::newsletter),
        )
        .route("/api/products/{id}", get(products::get_public))
        .route("/api/storefront/products", get(products::list_public))
        .fallback_service(ServeDir::new(static_dir).append_index_html_on_directories(true))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "saja-perfumes-rust",
    })
}

async fn ready(State(state): State<AppState>) -> Result<Json<ReadyResponse>, AppError> {
    sqlx::query("SELECT 1").execute(&state.db).await?;
    Ok(Json(ReadyResponse {
        status: "ready",
        database: "connected",
    }))
}
