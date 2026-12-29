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
8. Do not cut over while staff mutations remain gated pending owner approval; image upload, Telegram delivery, dynamic SEO parity, and browser E2E still require staging verification.

## Backup and restore utility

The repository includes `rust/scripts/sqlite-backup.sh`. It uses SQLite's online `.backup` command (rather than copying the main database file), verifies `PRAGMA integrity_check`, writes timestamp/size metadata, restricts backup file permissions, and retains the newest 14 backups by default. The backup directory must be outside the Git working tree and should be a durable storage location independent of the application container.

```sh
bash rust/scripts/sqlite-backup.sh backup /persistent/saja.db /secure-backups 14
bash rust/scripts/sqlite-backup.sh restore /secure-backups/saja-YYYYMMDDTHHMMSSZ.sqlite /isolated-restore/saja.db
```

Restore refuses to overwrite an existing destination. Rehearse with synthetic data or a protected staging copy. CI runs `rust/scripts/test-sqlite-backup.sh` against a synthetic WAL-mode database; a successful CI run is required before calling the backup test verified. This script does not configure Altare storage, remote replication, offsite retention, or provider snapshots; those must be configured and verified in the hosting account.

## Rollback

- Keep the Python deployment configuration and previous release artifact unchanged until the Rust release is approved.
- Roll back the application binary/configuration only: stop Rust completely, then start the previous Python release against the same persistent database after rehearsing Python startup against a copy that has received all four additive Rust migrations and compatibility backfills. Rust's current migration does not rewrite legacy tables, and retaining the same database preserves orders accepted during the Rust window.
- Do not restore a pre-cutover database snapshot over a database that has accepted new orders unless those post-snapshot orders have first been reconciled; otherwise valid customer orders would be lost.
- Rust startup verifies the legacy core tables, then applies versioned additive migrations `0001_order_idempotency.sql` and `0002_legacy_compat.sql`, plus the `0003_notification_outbox.sql` delivery queue and `0004_review_submissions.sql` review reservation ledger. It adds missing compatibility columns, auxiliary tables and indexes, extracts legacy gift-message text without discarding it, and backfills missing order-status history. It does not seed products, delete customer/order rows, or create a new empty store. Startup fails closed if required core tables are missing or a migration fails. Any future non-additive schema change requires a separately tested forward/rollback procedure.
- Never delete the idempotency ledger or replace the persistent database during rollback.


## Telegram notification behavior

Order creation writes a Telegram notification job to SQLite in the same transaction as the order. A background worker retries delivery with bounded exponential backoff, recovers jobs left processing after a crash, and retains sent/failed status. Delivery is at-least-once: a crash after Telegram accepts a message but before SQLite records success can cause a duplicate. Verify actual delivery and retry behavior in staging; never log the bot token or message contents.


## Additive startup migration for idempotent checkout

The Rust service applies `rust/migrations/0001_order_idempotency.sql`, `rust/migrations/0002_legacy_compat.sql`, and `rust/migrations/0003_notification_outbox.sql` plus `rust/migrations/0004_review_submissions.sql` automatically at startup after legacy review columns are ensured, but this does not replace a backup-first rollout. Before a first deployment, take a consistent protected backup, start the candidate binary against a copy, verify the new table and unique key, and run a synthetic checkout. Only then schedule the cutover. Keep the pre-migration backup and the Python rollback service until Rust checkout and order tracking have passed staging tests.

Example with the SQLite CLI (run from repository root; replace the path with the protected
staging copy, never a guessed production path):

```sh
sqlite3 /protected/staging-copy/saja.db < rust/migrations/0001_order_idempotency.sql
sqlite3 /protected/staging-copy/saja.db < rust/migrations/0002_legacy_compat.sql
sqlite3 /protected/staging-copy/saja.db < rust/migrations/0003_notification_outbox.sql
sqlite3 /protected/staging-copy/saja.db \
  "SELECT name FROM sqlite_master WHERE type='table' AND name='order_idempotency';"
```

These migrations create additive tables/indexes and add missing columns. The gift-message compatibility step only moves the legacy gift-card suffix into its dedicated column while preserving the remaining notes; the order-history step adds a first history event only where none exists; the review-submission step preserves all legacy reviews and backfills a unique customer/product reservation without deleting duplicate historical rows. They do not delete customer or order rows. Do not deploy the idempotent checkout handler until startup migration has been rehearsed successfully against a protected copy of the actual database.


## Latest CI evidence (not staging approval)

The candidate pipeline completed successfully on 2026-12-27 in [GitHub Actions run 52066861046](https://github.com/saveoo/perfum/actions/runs/52066861046). It passed Rust format/lint/tests, synthetic SQLite backup/restore/retention, baseline Playwright Chromium desktop/mobile journeys, release compilation, Docker build, and the runtime-image check excluding Python and database files. The browser report is attached as [saja-playwright-e2e](https://github.com/saveoo/perfum/actions/runs/52066861046/artifacts/17959001077).

This is CI verification only. It does not prove the Altare account's actual environment variables, volume mount, routing, health probe, restart policy, log forwarding, backup destination, or rollback behavior. Do not switch the live service. Complete a protected staging rehearsal and owner approval first.


## Latest container verification — 2026-12-28

The Rust production image and synthetic-volume runtime smoke test passed in [CI run 52186370152](https://github.com/saveoo/perfum/actions/runs/52186370152) and were reverified in [CI run 52186912582](https://github.com/saveoo/perfum/actions/runs/52186912582). The smoke test verified readiness, static storefront pages, product API, synthetic order creation, synthetic admin login and dashboard summary, container restart, and stock persistence on the mounted volume.

The image inspection verified that the runtime image contains no Python executable, legacy `server.py`, or bundled SQLite database. Docker defaults are `HOST=0.0.0.0`, `PORT=8000`, `SAJA_STATIC_DIR=/app/saja-perfumes`, and `SAJA_DB_PATH=/data/saja.db`. Mount a persistent volume at `/data`. Supply `ADMIN_PASSWORD` (or the supported legacy `SAJA_ADMIN_PASS`) and optional `TELEGRAM_BOT_TOKEN` / `TELEGRAM_CHAT_ID` via the platform secret manager, never in the image or repository.

This does **not** verify the actual Altare service, domain routing, platform environment-variable injection, volume persistence, health-probe configuration, restart policy, log forwarding, off-host backup destination or rollback controls. Altare access was not available; no live or staging service was changed.

### Remaining Altare gates

- Use a dedicated staging service and persistent volume; never point it at the production database.
- Apply migrations to a protected authorized copy or fixtures covering every known legacy schema.
- Verify customer/admin sessions, orders, image upload, Telegram configuration, backup/restore and rollback on staging.
- Confirm platform health/readiness probes use `/api/health` and `/api/ready`.
- Confirm off-host backups, retention, log forwarding and restart behavior.
- Record a rollback rehearsal and obtain owner approval before production cutover.

The old Python deployment configuration remains untouched as the rollback path.

## Latest verification addendum — 2026-12-28

This addendum supersedes earlier CI status notes. [GitHub Actions run 52188278221](https://github.com/saveoo/perfum/actions/runs/52188278221) completed successfully at commit `ba12a13df1369c1ac084bf89449e6fee649f2c9c`.

- Rust format, Clippy, unit/integration tests and release build passed.
- Synthetic SQLite backup, integrity, isolated restore, value comparison and retention passed.
- All six Playwright desktop/mobile journeys passed. [Report artifact](https://github.com/saveoo/perfum/actions/runs/52188278221/artifacts/18007068322).
- Docker production build, runtime image exclusion checks and synthetic persistent-volume container smoke test passed, including container restart and persisted stock.
- HTTP request-ID middleware is now enabled. Each request receives a generated 128-bit hex `X-Request-ID` response header; caller-supplied IDs are replaced. The tracing span records method and request ID only (not URL/query/body), and the subscriber emits structured JSON logs.
- No Altare service, production database, production traffic, real Telegram token or live deployment was accessed. Staging remains unverified.


## Admin export and customer-detail browser coverage — 2026-12-28

The Playwright suite now exercises the admin orders CSV export, customers CSV export, and customer detail response with associated orders using synthetic fixture data. Those browser assertions passed in the E2E step of [CI run 52239018363](https://github.com/saveoo/perfum/actions/runs/52239018363) at commit `d5b8152f352f10734b62ec66abff9b6188edb55c`. The full workflow completed successfully, including Docker build, runtime-image exclusion, and synthetic persistent-volume restart/persistence verification.

Altare remains unverified. No Altare service, platform secrets, persistent volume, domain routing, production database, or live deployment was accessed or changed.

### Review submission compatibility migration

Rust startup now also applies `0004_review_submissions.sql` after the legacy `reviews.user_id` and `reviews.order_id` columns are present. It adds a reservation table that enforces one review per customer/product without deleting historical review rows, including any duplicates already present in the legacy database. The reservation is linked to its review so a moderation deletion releases it. The migration must be included in the same protected-copy staging rehearsal as the other additive migrations.



## Full migration verification — 2026-12-28

[GitHub Actions run 52264912736](https://github.com/saveoo/perfum/actions/runs/52264912736) completed successfully at commit `4b033034f2a10314b6fa3872adc9803b9a4e9d49`. It passed Rust formatting, Clippy, all Rust tests including the 0004 legacy-review preservation test, release build, JavaScript checks, synthetic SQLite backup/restore, all seven Playwright desktop/mobile journeys, Docker production build, runtime-image exclusion and synthetic persistent-volume restart/persistence. [Playwright report](https://github.com/saveoo/perfum/actions/runs/52264912736/artifacts/18038465036).

This remains a CI gate only. Altare service configuration, persistent storage, routing, health probes, platform secrets, off-host backup, log forwarding, protected legacy-database migration, actual Telegram delivery and rollback rehearsal remain unverified. No staging or production service was changed.


The raw `0004_review_submissions.sql` file assumes `reviews.user_id` and `reviews.order_id` already exist. Rust startup ensures these compatibility columns before applying migration 0004. Do not run the 0004 SQL manually against an older schema until both columns have been confirmed or added in the isolated staging copy.


## Latest CI verification — 2026-12-29

[GitHub Actions run 52265867392](https://github.com/saveoo/perfum/actions/runs/52265867392) completed successfully on branch `migration/rust-backend` at commit `fc2ca68b18f550f10d84f0213126d28dbc257be5`. It reran the full workflow after the documentation and E2E updates: Rust formatting, Clippy, Rust tests, release build, JavaScript checks, SQLite backup/restore, all seven Playwright desktop/mobile journeys, Docker production build, Python/database exclusion, and synthetic persistent-volume restart/persistence. The Playwright report is available as [artifact 18036034501](https://github.com/saveoo/perfum/actions/runs/52265867392/artifacts/18036034501).

The review E2E journey submits two review requests concurrently for the same synthetic customer/product and asserts exactly one `201 Created` and one `409 Conflict`, then verifies the accepted review is marked as a verified purchase and a later duplicate is rejected. This is CI evidence only; it does not replace staging verification.

Altare account configuration, protected legacy database migration, actual Telegram delivery, off-host backups, log forwarding, and rollback rehearsal remain unverified. No live or staging service was accessed or changed.
