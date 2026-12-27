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

A new HTTP-level role-boundary test was added after that successful run and passed the Rust test stage in run 52186912582; the full workflow was still running when this note was written. These tests do not establish compatibility with every historical production schema. That requires a protected staging copy, explicit authorization and rollback rehearsal. Never use a live database for migration tests.
