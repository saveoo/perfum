# Database migration policy

The current SQLite database is a live legacy data store. This Rust migration deliberately
does not run schema-changing SQL at startup and does not create a replacement database.

Before adding migrations:
1. Reconstruct the complete current schema from the application source and schema-only fixtures.
2. Test every migration against synthetic copies of both the earliest supported schema and the
   latest Python schema.
3. Make migrations additive and repeatable where possible; preserve order, customer, product,
   coupon, message, staff, audit, and analytics records.
4. Back up the live database outside Git before any production migration.
5. Never run destructive migrations or a data copy against production without an explicit,
   separately confirmed operation.


## Order idempotency (0001)

The Rust service applies `0001_order_idempotency.sql` automatically after verifying that the configured SQLite database file already exists. This migration is additive and idempotent: it creates a separate idempotency ledger and does not alter or delete legacy customer, product, or order records.

Rehearse startup and checkout against a verified copy of the existing database before cutover. The ledger is applied automatically by Rust startup and must be retained while any order retry key may be replayed; do not truncate it as routine cleanup. Roll back the application binary without overwriting post-cutover orders with an older snapshot.


## Legacy schema compatibility migration (0002)

The Rust startup applies this migration after checking that the existing SQLite file contains the core storefront tables. The SQL file creates auxiliary tables only when absent. Rust then adds the legacy-compatible columns conditionally and runs the gift-message and order-history backfills inside the same transaction. Re-running startup is safe. The migration does not seed products/coupons or delete customer/order records.


## Durable notification outbox (0003)

The Rust service creates the outbox table at startup. Each new order inserts its notification row in the same SQLite transaction as the order and idempotency response. The worker records attempts, schedules bounded exponential retries, recovers stale claims after process restart, and retains sent/failed status. Delivery is at-least-once because Telegram does not provide a sendMessage idempotency key.
