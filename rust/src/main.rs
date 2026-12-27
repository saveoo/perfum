use anyhow::Context;
use saja_perfumes::{
    config, db, routes,
    services::{analytics, notifications},
};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .json()
        .with_current_span(true)
        .with_span_list(true)
        .with_target(true)
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("saja_perfumes=info,tower_http=info")),
        )
        .init();

    let config = config::Config::from_env().context("invalid server configuration")?;
    let pool = db::connect(&config.database_path)
        .await
        .context("could not connect to the configured Saja SQLite database")?;

    let maintenance_pool = pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(6 * 60 * 60));
        loop {
            interval.tick().await;
            if let Err(error) = analytics::run_maintenance(&maintenance_pool).await {
                tracing::error!(%error, "scheduled database maintenance failed");
            }
        }
    });

    let notification_pool = pool.clone();
    tokio::spawn(async move {
        notifications::run_outbox(notification_pool).await;
    });

    let state = routes::AppState { db: pool };
    let app = routes::router(state, &config.static_dir);

    let listener = TcpListener::bind((config.host.as_str(), config.port))
        .await
        .with_context(|| format!("could not bind to {}:{}", config.host, config.port))?;

    tracing::info!(
        address = %listener.local_addr()?,
        database = %config.database_path.display(),
        static_dir = %config.static_dir.display(),
        "Saja Rust server is ready"
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("HTTP server stopped unexpectedly")?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to listen for Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "failed to listen for SIGTERM"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("shutdown signal received");
}
