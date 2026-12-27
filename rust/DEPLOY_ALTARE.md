# Altare deployment preparation — Rust

This document prepares a manual, reversible deployment. It does not deploy or switch the live service.

## Runtime

- Build from the repository root with Rust stable matching `rust/rust-toolchain.toml`.
- Release build: `cargo build --locked --release --manifest-path rust/Cargo.toml`.
- Binary: `rust/target/release/saja-server`.
- Start command from repository root: `./rust/target/release/saja-server`.
- Bind address: `HOST=0.0.0.0`; listen port: `PORT` (default `8000`; Altare must route its assigned port to this process).
- Static files: `SAJA_STATIC_DIR=/absolute/path/to/repository/saja-perfumes`.
- Database: `SAJA_DB_PATH=/absolute/path/on/persistent-volume/saja.db`. Mount a persistent writable volume at the chosen path and point this variable to the existing database copy. The application refuses to create a missing database.
- Owner password: keep the existing secret in `SAJA_ADMIN_PASS` (legacy name) or use `ADMIN_PASSWORD`. Do not commit either value.
- Optional analytics flag: `SAJA_ANALYTICS_ENABLED=true|false`.
- Optional Telegram alerts: preserve the existing `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID` secrets. Leave both unset to disable alerts. Do not put their values in the image, repository, or logs.

## Preflight

1. Build and test in a staging container using a synthetic SQLite database only.
2. Verify `/api/health` and `/api/ready`; readiness must fail if SQLite is unavailable.
3. Confirm static assets and image paths resolve from the configured static directory.
4. Run API contract tests, storefront checkout, customer login/session, order tracking, admin order/product/report journeys, and role denial checks.
5. Back up the current production database outside the image and repository; verify restore on a separate staging volume.
6. Confirm the persistent volume survives container replacement and that only one writer process is active for the SQLite file.
7. Verify Altare's health check uses `/api/ready`, and configure log collection for structured tracing output.
8. Do not cut over while staff management, image upload, Telegram notifications, dynamic SEO parity, and browser E2E remain unresolved.

## Rollback

- Keep the Python deployment configuration and previous release artifact unchanged until the Rust release is approved.
- On rollback, restore the previous Python start command and matching application artifact; point it at the same database only after confirming no Rust schema or data changes were introduced.
- Current Rust code intentionally performs no startup schema migrations. If any future release changes the schema, take and verify a backup first and define a tested forward/rollback migration before deployment.
- Never delete or replace the persistent database during rollback.


## Telegram notification behavior

Rust sends a Telegram order alert after the order and its line items commit successfully. It makes up to three in-memory delivery attempts. This is best-effort delivery, not a durable queue: a process crash between commit and successful send can lose an alert. Monitor structured warning logs and keep the legacy Python service available for rollback until a durable notification outbox is implemented and tested.
