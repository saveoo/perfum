use std::path::Path;

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use sqlx::SqlitePool;
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::{
    error::AppError,
    services::{communication, orders, products, settings},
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
        // Keep the existing public API paths and response contract.
        .route("/api/products", get(products::list_public))
        .route("/api/settings", get(settings::get_public))
        .route("/api/orders/track", get(orders::track))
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
