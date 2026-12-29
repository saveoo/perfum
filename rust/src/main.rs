use anyhow::Context;
use saja_perfumes::{
    config, db, routes,
    services::{analytics, notifications, telegram_store},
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

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let maintenance_pool = pool.clone();
    let mut maintenance_shutdown = shutdown_rx.clone();
    let mut maintenance_worker = tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(6 * 60 * 60));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if let Err(error) = analytics::run_maintenance(&maintenance_pool).await {
                        tracing::error!(%error, "scheduled database maintenance failed");
                    }
                }
                changed = maintenance_shutdown.changed() => {
                    if changed.is_err() || *maintenance_shutdown.borrow() {
                        break;
                    }
                }
            }
        }
        tracing::info!("analytics maintenance worker stopped");
    });

    let notification_pool = pool.clone();
    let notification_shutdown = shutdown_rx.clone();
    let mut notification_worker = tokio::spawn(async move {
        notifications::run_outbox(notification_pool, notification_shutdown).await;
    });

    let store_bot_pool = pool.clone();
    let store_bot_shutdown = shutdown_rx.clone();
    let mut store_bot_worker = tokio::spawn(async move {
        telegram_store::run_store_bot(store_bot_pool, store_bot_shutdown).await;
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

    let _ = shutdown_tx.send(true);
    for (worker_name, worker) in [
        ("analytics-maintenance", &mut maintenance_worker),
        ("telegram-outbox", &mut notification_worker),
        ("telegram-storefront", &mut store_bot_worker),
    ] {
        match tokio::time::timeout(std::time::Duration::from_secs(40), &mut *worker).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::error!(worker = worker_name, %error, "background worker stopped with an error")
            }
            Err(_) => {
                tracing::warn!(
                    worker = worker_name,
                    "background worker did not stop before the shutdown deadline"
                );
                worker.abort();
            }
        }
    }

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
