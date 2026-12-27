use std::path::Path;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::HeaderValue,
    middleware::{self, Next},
    response::Response,
    routing::{any, get, post},
};
use rand::RngCore;
use serde::Serialize;
use sqlx::SqlitePool;
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::{
    error::AppError,
    services::{
        admin, admin_communication, admin_coupons, admin_customers, admin_legacy, admin_orders,
        admin_products, analytics, auth, communication, coupons, dashboard, orders, products,
        reports, reviews, settings,
    },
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
    let protected_admin = Router::new()
        .route("/api/admin", any(admin::not_found))
        .route("/api/admin/me", get(admin::me))
        .route("/api/admin/orders", get(admin_orders::list))
        .route("/api/admin/orders/alerts", get(admin_legacy::order_alerts))
        .route("/api/admin/reports", get(reports::summary))
        .route("/api/admin/summary", get(dashboard::summary))
        .route("/api/admin/analytics", get(analytics::admin_summary))
        .route(
            "/api/admin/coupons",
            get(admin_coupons::list).post(admin_coupons::create),
        )
        .route(
            "/api/admin/coupons/{code}",
            axum::routing::patch(admin_coupons::update).delete(admin_coupons::delete),
        )
        .route("/api/admin/orders/export", get(admin_orders::export))
        .route(
            "/api/admin/upload",
            post(admin_legacy::upload_image).layer(DefaultBodyLimit::max(8_000_000)),
        )
        .route("/api/admin/auth-events", get(admin_legacy::auth_events))
        .route("/api/admin/audit-log", get(admin_legacy::audit_log))
        .route("/api/admin/staff", get(admin_legacy::staff))
        .route("/api/admin/reviews", get(admin_legacy::reviews))
        .route(
            "/api/admin/reviews/{id}",
            axum::routing::delete(admin_legacy::delete_review),
        )
        .route(
            "/api/admin/settings",
            axum::routing::patch(admin_legacy::update_settings),
        )
        .route("/api/admin/messages", get(admin_communication::messages))
        .route(
            "/api/admin/messages/{id}",
            axum::routing::patch(admin_communication::update_message)
                .delete(admin_communication::delete_message),
        )
        .route(
            "/api/admin/newsletter",
            get(admin_communication::newsletter),
        )
        .route(
            "/api/admin/newsletter/export",
            get(admin_communication::export_newsletter),
        )
        .route(
            "/api/admin/newsletter/{id}",
            axum::routing::delete(admin_communication::delete_subscriber),
        )
        .route(
            "/api/admin/products",
            get(admin_products::list).post(admin_products::create),
        )
        .route(
            "/api/admin/products/{id}",
            axum::routing::get(admin::not_found)
                .patch(admin_products::update)
                .delete(admin_products::archive),
        )
        .route("/api/admin/customers", get(admin_customers::list))
        .route("/api/admin/customers/export", get(admin_customers::export))
        .route("/api/admin/customers/{phone}", get(admin_customers::detail))
        .route(
            "/api/admin/orders/{id}",
            get(admin_orders::detail).patch(admin_orders::update_status),
        )
        .route("/api/admin/orders/{id}/notes", post(admin_orders::add_note))
        .route("/api/admin/logout", post(admin::logout))
        .route("/api/admin/2fa/setup", post(admin::totp_setup))
        .route("/api/admin/2fa/verify", post(admin::totp_verify))
        .route("/api/admin/{*path}", any(admin::not_found))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            admin::guard,
        ));

    Router::new()
        .route("/api/health", get(health))
        .route("/api/ready", get(ready))
        .route("/api/auth/me", get(auth::me))
        .route("/api/account/orders", get(auth::account_orders))
        .route("/api/account/security-events", get(auth::security_events))
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/admin/login", post(admin::login))
        .route("/product.html", get(products::seo_product_page))
        .route("/sitemap.xml", get(products::sitemap))
        .route("/api/products", get(products::list_public))
        .route("/api/settings", get(settings::get_public))
        .route("/api/orders/track", get(orders::track))
        .route("/api/orders", post(orders::create))
        .route("/api/analytics/event", post(analytics::event))
        .route(
            "/api/products/{id}/reviews",
            get(reviews::list).post(reviews::create),
        )
        .route("/api/coupons/validate", post(coupons::validate))
        .route("/api/contact", post(communication::contact))
        .route("/api/newsletter", post(communication::newsletter))
        .route("/api/products/{id}", get(products::get_public))
        .route("/api/storefront/products", get(products::list_public))
        .merge(protected_admin)
        .fallback_service(ServeDir::new(static_dir).append_index_html_on_directories(true))
        .with_state(state)
        .layer(
            TraceLayer::new_for_http().make_span_with(|request: &Request| {
                let request_id = request
                    .headers()
                    .get("x-request-id")
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("missing");
                tracing::info_span!(
                    "http_request",
                    method = %request.method(),
                    request_id = %request_id
                )
            }),
        )
        .layer(middleware::from_fn(attach_request_id))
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


async fn attach_request_id(mut request: Request, next: Next) -> Response {
    // Always replace caller-supplied IDs so they cannot inject log correlation values.
    let mut bytes = [0_u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let request_id = hex::encode(bytes);
    let value = HeaderValue::from_bytes(request_id.as_bytes())
        .unwrap_or_else(|_| HeaderValue::from_static("invalid"));
    request.headers_mut().insert("x-request-id", value.clone());
    let mut response = next.run(request).await;
    response.headers_mut().insert("x-request-id", value);
    response
}
