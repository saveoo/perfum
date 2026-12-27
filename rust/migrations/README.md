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

Run against a verified backup first, inspect the resulting schema, and rehearse rollback by
restoring the pre-migration backup. Do not deploy the new checkout handler until this migration
has been applied successfully. The ledger must be retained while any order retry key may be
replayed; do not truncate it as routine cleanup.


## Legacy schema compatibility migration (0002)

The Rust startup applies this migration after checking that the existing SQLite file contains the core storefront tables. The SQL file creates auxiliary tables only when absent. Rust then adds the legacy-compatible columns conditionally and runs the gift-message and order-history backfills inside the same transaction. Re-running startup is safe. The migration does not seed products/coupons or delete customer/order records.
