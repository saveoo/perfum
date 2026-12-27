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


## Mandatory additive migration before idempotent checkout

The Rust checkout endpoint now requires the `order_idempotency` table. Before deploying this
revision to any existing database:

1. Stop writes to the target database or take a consistent SQLite backup using the SQLite backup
   API / `VACUUM INTO` to a protected location.
2. Inspect the backup and confirm it can be opened.
3. Apply `rust/migrations/0001_order_idempotency.sql` to the backup first.
4. Verify the table and unique primary key exist, then rehearse application startup and a synthetic
   checkout against that migrated copy.
5. Only after successful verification, schedule the same additive migration against the live
   database during a controlled maintenance window.
6. Keep the pre-migration backup and the Python rollback service until Rust checkout and order
   tracking have passed staging tests.

Example with the SQLite CLI (run from repository root; replace the path with the protected
staging copy, never a guessed production path):

```sh
sqlite3 /protected/staging-copy/saja.db < rust/migrations/0001_order_idempotency.sql
sqlite3 /protected/staging-copy/saja.db \
  "SELECT name FROM sqlite_master WHERE type='table' AND name='order_idempotency';"
```

This migration creates only a new table and index. It does not rewrite existing order or customer
rows. Do not deploy the idempotent checkout handler before this migration is applied.
