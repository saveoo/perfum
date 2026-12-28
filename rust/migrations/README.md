# Database migration policy

The current SQLite database is a live legacy data store. Rust startup verifies the existing core tables, then applies the versioned additive compatibility migrations in a transaction. It never creates a replacement database or runs destructive schema changes.

Before adding migrations:
1. Continue reconstructing the complete supported schema from application source and schema-only fixtures.
2. Test every migration against synthetic copies of both the earliest supported schema and the latest Python schema; current tests cover representative legacy structures and loss-preserving backfills, not every historical production variant.
3. Keep migrations additive and repeatable; preserve order, customer, product, coupon, message, staff, audit, and analytics records.
4. Back up the live database outside Git before any production migration and rehearse restore on an isolated volume.
5. Never run destructive migrations or a data copy against production without an explicit, separately confirmed operation.


## Backup prerequisite

Before applying any migration to a real legacy database, create a consistent SQLite Online Backup using `rust/scripts/sqlite-backup.sh` and store it outside the repository and application container. Verify its integrity and rehearse restoring it to a new isolated path. The script intentionally refuses to overwrite an existing restore destination. Automated backup/restore/retention coverage passed in GitHub Actions run 52066861046 using synthetic WAL-mode SQLite data only; it is not evidence that a production backup has been made or that Altare's persistent storage is configured.

## Order idempotency (0001)

The Rust service applies `0001_order_idempotency.sql` automatically after verifying that the configured SQLite database file already exists. This migration is additive and idempotent: it creates a separate idempotency ledger and does not alter or delete legacy customer, product, or order records.

Rehearse startup and checkout against a verified copy of the existing database before cutover. The ledger is applied automatically by Rust startup and must be retained while any order retry key may be replayed; do not truncate it as routine cleanup. Roll back the application binary without overwriting post-cutover orders with an older snapshot.


## Legacy schema compatibility migration (0002)

The Rust startup applies this migration after checking that the existing SQLite file contains the core storefront tables. The SQL file creates auxiliary tables only when absent. Rust then adds the legacy-compatible columns conditionally and runs the gift-message and order-history backfills inside the same transaction. Re-running startup is safe. The migration does not seed products/coupons or delete customer/order records.


## Durable notification outbox (0003)

The Rust service creates the outbox table at startup. Each new order inserts its notification row in the same SQLite transaction as the order and idempotency response. The worker records attempts, schedules bounded exponential retries, recovers stale claims after process restart, and retains sent/failed status. Delivery is at-least-once because Telegram does not provide a sendMessage idempotency key.


## Latest verification status

The synthetic SQLite backup/restore/retention test passed in [CI run 52066861046](https://github.com/saveoo/perfum/actions/runs/52066861046). No live database or protected production-like copy was opened. Historical schema compatibility remains limited to the documented synthetic fixtures until a protected staging copy is authorized and tested.


## Verification evidence — 2026-12-28

[CI run 52186370152](https://github.com/saveoo/perfum/actions/runs/52186370152) passed. It includes synthetic legacy-shaped SQLite migration tests and an operational backup/restore test.

The backup test creates a disposable SQLite database in WAL mode, creates a consistent online backup, runs integrity checks, restores to a separate path, compares key records/values, checks retention behavior and confirms restore refuses to overwrite an existing destination. No production database or customer data was opened.

Telegram outbox tests use an in-process mock HTTP endpoint and cover HTTP 429, HTTP 5xx, timeouts, persisted retry scheduling and recovery of a stale `processing` claim after restart. Synthetic order/outbox records are isolated in an in-memory SQLite database.

A new HTTP-level role-boundary test was added after that successful run and the full workflow, including Docker verification, subsequently passed in run 52186912582. These tests do not establish compatibility with every historical production schema. That requires a protected staging copy, explicit authorization and rollback rehearsal. Never use a live database for migration tests.

## Latest verification addendum — 2026-12-28

This addendum supersedes earlier CI status notes. [GitHub Actions run 52188278221](https://github.com/saveoo/perfum/actions/runs/52188278221) completed successfully at commit `ba12a13df1369c1ac084bf89449e6fee649f2c9c`.

- Rust format, Clippy, unit/integration tests and release build passed.
- Synthetic SQLite backup, integrity, isolated restore, value comparison and retention passed.
- All six Playwright desktop/mobile journeys passed. [Report artifact](https://github.com/saveoo/perfum/actions/runs/52188278221/artifacts/18007068322).
- Docker production build, runtime image exclusion checks and synthetic persistent-volume container smoke test passed, including container restart and persisted stock.
- HTTP request-ID middleware is now enabled. Each request receives a generated 128-bit hex `X-Request-ID` response header; caller-supplied IDs are replaced. The tracing span records method and request ID only (not URL/query/body), and the subscriber emits structured JSON logs.
- No Altare service, production database, production traffic, real Telegram token or live deployment was accessed. Staging remains unverified.

## One review per customer and product (0004)

The Rust service applies `0004_review_submissions.sql` after ensuring legacy review columns exist. It creates a separate reservation ledger with a unique customer/product key and a foreign key to the selected review. Existing review rows are never deleted or rewritten; if historical duplicates exist, the earliest review receives the reservation while all prior records remain intact. Deleting a moderated review cascades its reservation so the customer may submit a replacement. Synthetic migration tests cover preservation of historical duplicate rows and rejection of a second reservation.



## Review reservation verification — 2026-12-28

The full migration and application quality gate passed in [CI run 52264912736](https://github.com/saveoo/perfum/actions/runs/52264912736) at commit `4b033034f2a10314b6fa3872adc9803b9a4e9d49`. Rust migration tests preserved two historical reviews for the same synthetic customer/product while backfilling only one reservation, and confirmed that a second reservation is rejected. The Playwright journey verified a delivered-order customer can review, a second review is rejected with conflict, and admin moderation deletion releases the reservation. All data was synthetic. No protected production database or Altare staging service was accessed.
