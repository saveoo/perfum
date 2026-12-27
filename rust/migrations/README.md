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
