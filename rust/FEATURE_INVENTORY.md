# Saja legacy feature inventory — Rust cutover

Snapshot: 2026-12-27, branch `migration/rust-backend`.

This inventory was built from the legacy Python handlers, JavaScript API calls, HTML pages, Rust router/services, and CI/deployment files. The SQLite database file was excluded from inspection; no production data was read.

## Frontend pages and assets

| Area | Legacy files | Rust status |
|---|---|---|
| Home | `index.html` | Served as a static asset by Axum |
| Catalog | `shop.html` | Served; product API in Rust |
| Product detail | `product.html` | Served; product/review APIs and product-specific SEO metadata/JSON-LD in Rust |
| Cart and checkout | `checkout.html` | Static UI; Rust order creation and coupon validation |
| Customer account | `account.html`, `account-nav.js` | Static UI; Rust login/session/orders/security-event APIs |
| Order tracking | `track.html` | Static UI; Rust tracking API |
| Quiz | `quiz.html` | Static UI; confirm any server-side/persistent quiz behavior before cutover |
| Contact | `contact.html` | Static UI; Rust message API |
| Brand/content | `about.html`, `shipping.html`, `privacy.html`, `terms.html` | Served as static assets |
| Admin | `admin.html` | Static UI; all currently referenced admin API calls have Rust route coverage; employee mutations remain gated |
| Shared presentation | `styles.css`, `app.js`, `storefront-v2.js`, `analytics.js` | Static assets served by Axum; JavaScript remains JavaScript, not Rust/Leptos |

## Legacy server capabilities discovered

The Python server contains handlers for:

- Public catalog, product detail, product reviews, settings, order creation, coupon validation, order tracking, contact, newsletter, and analytics events.
- Customer registration, login, logout, current session, account orders, and security events.
- Admin login/logout, TOTP setup/verification, current actor/permissions, dashboard summary, orders, order details/status/history, internal order notes, order alerts, order export, customers and customer detail, reports, analytics, staff management, audit log, auth events, newsletter, messages, reviews, coupons, products, settings, and image upload.
- Shared business logic for price/stock/coupon/shipping calculations, order notifications, audit records, analytics retention/aggregation, password hashing, TOTP, image-signature validation, static file serving, and dynamic product SEO markup.

The legacy handler names include `handle_list_products`, `handle_get_product`, `handle_list_reviews`, `handle_create_review`, `handle_customer_register`, `handle_customer_login`, `handle_customer_logout`, `handle_customer_orders`, `handle_customer_security_events`, `handle_validate_coupon`, `handle_create_order`, `handle_track_order`, `handle_admin_login`, `handle_admin_orders`, `handle_admin_order_detail`, `handle_update_order`, `handle_admin_customers`, `handle_admin_reports`, `handle_admin_analytics`, `handle_admin_staff_list`, `handle_admin_staff_create`, `handle_admin_staff_update`, `handle_admin_audit_log`, `handle_admin_auth_events`, `handle_admin_totp_setup`, `handle_admin_totp_verify`, `handle_admin_newsletter`, `handle_admin_messages`, `handle_admin_reviews`, `handle_admin_coupons`, `handle_admin_products`, `handle_update_settings`, `handle_upload_image`, `notify_telegram`, `aggregate_expired_analytics`, and `render_product_seo`.

## Database entities found in Python schema declarations

`products`, `users`, `customer_sessions`, `auth_events`, `orders`, `coupons`, `reviews`, `review_submissions`, `messages`, `newsletter`, `admin_sessions`, `admin_users`, `admin_audit_log`, `analytics_events`, `analytics_daily`, `analytics_meta`, `admin_totp_settings`, `settings`, `order_status_history`, and `order_internal_notes`.

The production schema may include additive columns and indexes beyond the declarations in this source snapshot. Reconstruct and test the complete schema using synthetic fixtures; do not infer it from or open the committed database file.

## API and cutover gaps

### Implemented in Rust (source-level; CI result still required)

- Public products/list/detail, reviews, settings, order tracking, transactional order creation, coupon validation, contact, newsletter, and analytics events.
- Customer registration/login/logout/current session, customer-owned order listing, and customer-owned security-event history.
- Admin login/logout/current actor, owner TOTP setup/verification, dashboard summary, orders/list/detail/status/notes/export, customers/list/detail/export, reports, analytics, products CRUD/archive, coupons CRUD, messages, newsletter, order alerts, auth-event history, audit-log reads, review listing/deletion, and allow-listed settings updates.
- Admin review deletion and settings changes are written with audit records. Review deletion cascades the customer/product reservation.
- The Rust admin login now accepts the legacy `SAJA_ADMIN_PASS` environment variable as a fallback to `ADMIN_PASSWORD`.

### Not yet migrated or not proven

- Admin employee directory: owner-only read endpoint migrated with credential/TOTP secret redaction. Employee creation, role changes, activation, and password resets remain pending because they change account access and require explicit owner approval.
- Admin image upload: migrated to Rust with 5 MiB limit, strict data-URL MIME validation, JPEG/PNG/WebP signature checks, server-generated collision-resistant filenames, canonicalized storage path checks, bounded request body, and audit logging.
- Telegram order notifications: Rust writes an outbox row in the order transaction and a background worker delivers Arabic alerts using the legacy `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID` environment variables. Delivery uses bounded exponential retries and stale-claim recovery; it is at-least-once, so a rare duplicate is possible after a crash immediately following Telegram acceptance.
- Background maintenance: Rust now runs a six-hour Tokio maintenance task for 90-day analytics aggregation, 180-day auth-event retention, and expired customer/admin session cleanup. Analytics aggregation reserves the SQLite writer before reading and deletes source rows in the same transaction to prevent concurrent double counting; the maintenance behavior has unit coverage, pending CI confirmation.
- Dynamic per-product SEO: Rust now serves `/product.html?id=...` from the active product record, preserving the existing static page and storefront JavaScript while rendering title, description, canonical, Open Graph, Twitter metadata, and Product JSON-LD. `/sitemap.xml` is generated from active database products; `robots.txt` remains a static asset. SEO unit tests are added and passed in GitHub Actions (format, Clippy, full test suite, and release build).
- Customer password reset, profile editing, and saved-address management were not found as dedicated API handlers in the inspected Python server. They are not legacy endpoints to port, but remain unmet items if required in the new product scope.
- Leptos SSR/hydration has not been adopted. Existing HTML/CSS/JS are static assets; that is acceptable as a transitional frontend, but must not be described as a Rust frontend rewrite.
- Browser end-to-end coverage, broader concurrency/load stress beyond the new two-request file-backed SQLite race test, real Altare deployment rehearsal, backup/restore rehearsal, and monitoring/alerting remain outstanding.
- Existing `saja-perfumes/render.yaml` still specifies Python. No production deployment or cutover has been performed.

## Security and data handling

- Do not change customer credential formats, owner password, employee accounts, TOTP enrollment, or production sessions as part of this code-only phase.
- The repository tree currently contains `saja-perfumes/saja.db`. Its bytes were not retrieved. Treat this as a repository hygiene/security incident to review separately; do not delete it or rewrite Git history during this migration task.
- Never run schema-changing SQL against the live database in this phase.


## Verification update

The GitHub Actions Rust quality gate completed successfully on 2026-12-27: rustfmt verification, Clippy with warnings denied, all Rust tests, release compilation, Node syntax checks for storefront and inline dashboard JavaScript, Docker image construction, and a runtime-image exclusion check for Python and SQLite data files. The file-backed concurrent-checkout test passed in the same gate. This is source/build verification only; it does not replace browser E2E, Altare staging rehearsal, or production data compatibility testing.


## Latest additions (2026-12-27)

- The owner-only staff directory is read-only and never selects or returns password hashes or TOTP secrets. Account mutations remain gated.
- Product image uploads now match the legacy JSON data-URL contract and return the same `images/...` path shape. Only recognized JPEG, PNG, and WebP signatures are accepted.
- New orders enqueue a Telegram alert in SQLite in the same transaction as order creation. A background worker retries with bounded exponential backoff and recovers stale processing rows after restart; delivery is at-least-once.
- Cairo midnight cutoffs now use the timezone database so winter UTC+2 and summer UTC+3 are both handled correctly.


- Order idempotency: checkout now sends a per-attempt random key retained in session storage across network failures. Rust hashes the complete request, reserves the SQLite writer before replay lookup, and stores the exact response in the same transaction as the order and stock decrement. Replays return the prior response without decrementing stock or notifying twice. Requires additive migration `0001_order_idempotency.sql`, applied idempotently at startup after the existing database file is verified. Rehearse against a protected backup before cutover.


- Legacy SQLite compatibility: Rust startup now verifies required core tables, applies idempotency and legacy-compatibility migrations, adds the columns previously ensured by Python, creates auxiliary audit/analytics/history tables and indexes, and performs the legacy gift-message/history backfills transactionally. It refuses an empty or unrelated SQLite file and never seeds demo products.


## Synthetic legacy migration verification

Rust integration tests now create a synthetic database matching the legacy Python schema shape, run `db::apply_migrations`, and assert that existing product stock, coupons, order status, notes, and records remain intact. They also verify that legacy gift-message extraction preserves the remaining notes and that running migrations twice does not duplicate order history. These tests do not open or modify the repository's real SQLite file.

## Current CI scope

The successful CI run 52066861046 verifies formatting, Clippy, the complete Rust unit/integration suite, release build, SQLite backup/restore/retention against synthetic WAL data, Playwright Chromium desktop/mobile journeys against a disposable Rust server, Docker image build, and absence of Python/database artifacts in the runtime image. The browser suite currently covers storefront catalog/search/filter/cart, product SEO, coupon validation, order creation/idempotency/tracking, customer registration/logout, and synthetic admin login/dashboard access. It is a baseline, not exhaustive coverage of every checkout/admin feature. Altare environment validation, real Telegram delivery, protected production-like migration/restore rehearsal, and cutover remain blockers.


## Additional reliability checks (2026-12-27)

- Checkout idempotency now has a file-backed SQLite concurrency test that races two identical requests across a five-connection pool and asserts one order, one stock decrement, one outbox row, and identical response bodies.
- Readiness has a negative-path API test: `/api/ready` must return an error when the SQLite pool is closed. This does not replace a real process/container probe against a mounted persistent volume.


## Verification and backup update (2026-12-27)

- Fixed malformed raw string assertions in `rust/tests/api.rs` and aligned the file with rustfmt; the final successful CI run includes the correction.
- Added `rust/scripts/sqlite-backup.sh`: consistent SQLite Online Backup API snapshot (including databases using WAL), integrity check, timestamp/size metadata, restrictive file permissions, retention pruning, and restore to a new destination only. The backup directory is rejected when it is inside the Git working tree.
- Added `rust/scripts/test-sqlite-backup.sh` using a synthetic WAL-mode database. It verifies backup, integrity, isolated restore, preservation of product stock and order totals, and refusal to overwrite an existing destination.
- Added the backup/restore test to `.github/workflows/rust-ci.yml`; CI installs the SQLite CLI before running the fixture.
- Backup code is Implemented and its synthetic CI test is Tested in run 52066861046. This does not verify Altare persistent storage, offsite copies, or an actual production backup.
- Playwright is Implemented and Browser verified for the listed baseline journeys in run 52066861046, on Chromium desktop and mobile emulation. Full cart editing/checkout form interactions, complete admin module coverage, responsive browser matrix, and other negative/security flows remain incomplete.
- No Altare staging, production database rehearsal, real Telegram delivery, or restore of a protected production-like database has been performed.
- Employee account creation, role changes, activation/deactivation, password resets, and authentication changes remain Pending approval and are intentionally not implemented.


## Additional admin authorization coverage (2026-12-28)

- Added an HTTP-level integration test using synthetic admin sessions. It asserts that manager sessions are denied the owner-only staff directory, audit log, and 2FA setup routes, and that orders-role sessions are denied reports, analytics, and catalog access.
- This test was committed after the last fully successful CI run. It is implemented but remains **pending CI verification**; do not count it as passed until the new workflow run completes successfully.


## Latest successful verification — 2026-12-27

- Branch head at verification: `878fed167c8b59053f33297c0ad7235a80a297f2`.
- GitHub Actions run: [52066861046](https://github.com/saveoo/perfum/actions/runs/52066861046) — conclusion: success.
- Verified stages: rustfmt, Clippy, Rust tests, release build, storefront/inline JavaScript syntax, synthetic SQLite backup/restore/retention, Playwright desktop/mobile Chromium baseline journeys, Docker image build, and runtime image exclusion check for Python and SQLite data.
- Playwright artifact: [saja-playwright-e2e](https://github.com/saveoo/perfum/actions/runs/52066861046/artifacts/17959001077).
- These checks do not constitute Staging verified. No Altare service, live database, Telegram token, or production traffic was used.

## Authoritative verification status — 2026-12-28

This section supersedes older verification summaries above. Branch head when recorded: `389d32a50aacc1b025ea11a9093312a5d783e102`.

- Last fully successful end-to-end CI: [run 52186370152](https://github.com/saveoo/perfum/actions/runs/52186370152).
- A subsequent run, [52186912582](https://github.com/saveoo/perfum/actions/runs/52186912582), completed successfully, including rustfmt, Clippy, Rust tests (including the HTTP-level role-boundary test), release build, SQLite backup/restore, six Playwright journeys, Docker build, Python/database image exclusion and synthetic-volume container restart/persistence.
- Playwright report: [saja-playwright-e2e artifact](https://github.com/saveoo/perfum/actions/runs/52186370152/artifacts/18006587081).
- The successful 521863 run also built the production image, verified the runtime image excludes Python and embedded database files, and passed the synthetic-volume container smoke test including restart persistence.
- **Staging verified:** No. No Altare service, live traffic, production database, real Telegram token or production backup was accessed.
- **Pending approval:** all employee/account mutations, role changes, activation/deactivation, password resets and TOTP changes. Rust exposes staff listing only; no employee mutation was performed.
- **Not implemented:** Rust `POST /api/admin/staff` and `PATCH /api/admin/staff/{id}` routes are intentionally absent pending owner approval.
- **Browser verified:** order/customer/newsletter CSV exports; message status update/deletion; newsletter subscription validation, duplicate handling, export and deletion; verified-purchase review eligibility, creation, duplicate rejection and moderation deletion; public contact intake and analytics event acceptance.
- **Implemented but not fully tested:** admin settings writes and TOTP setup/verification. Employee mutations remain withheld pending explicit owner approval.
- **Blocked:** proving every historical SQLite schema shape and rehearsing production rollback requires an authorized protected staging copy.

### Status meanings

- **Implemented:** code path exists.
- **Tested:** automated test exercises the behavior.
- **Browser verified:** Playwright exercised the browser interaction.
- **Staging verified:** exercised against a dedicated staging service and protected staging data.
- **Pending approval:** do not perform the mutation without owner approval.
- **Not implemented:** no Rust replacement exists.
- **Blocked:** safe evidence/access is unavailable.

The Rust production image is Python-free, but the old Python server, Dockerfile and Render deployment configuration remain in the repository as rollback assets. The live deployment configuration has not been switched.


### Python dependency audit

| File / location | Classification | Current treatment |
|---|---|---|
| `saja-perfumes/server.py` | Legacy operational runtime | Retained for rollback; not included in the Rust runtime image |
| `saja-perfumes/Dockerfile` | Legacy deployment image | Python image retained; not used by the Rust Docker build |
| `saja-perfumes/render.yaml` | Legacy deployment configuration | Still starts `python server.py`; deliberately not switched |
| `saja-perfumes/requirements.txt` | Legacy dependency manifest | Standard-library-only Python; no external packages |
| `saja-perfumes/backup.py` | Legacy operations utility | Retained; Rust backup script is separate |
| `saja-perfumes/tests/*.py` | Development regression tests | Not part of Rust runtime |
| `.github/workflows/python-tests.yml` | Legacy CI tooling | Runs Python tests on `main` and `feat/pro-admin-dashboard`; not the Rust migration workflow |
| `rust/src/**/*.rs` | Rust application source | Scanned 25 files; no Python subprocess/runtime invocation found |

The Rust Docker image check separately proves the runtime image has no `python3`, legacy `server.py` or bundled `saja.db`. Python remains in the repository only for the legacy service, its tests, backup utility and rollback/deployment path.

## Latest verification addendum — 2026-12-28

This addendum supersedes earlier CI status notes. [GitHub Actions run 52188278221](https://github.com/saveoo/perfum/actions/runs/52188278221) completed successfully at commit `ba12a13df1369c1ac084bf89449e6fee649f2c9c`.

- Rust format, Clippy, unit/integration tests and release build passed.
- Synthetic SQLite backup, integrity, isolated restore, value comparison and retention passed.
- All six Playwright desktop/mobile journeys passed. [Report artifact](https://github.com/saveoo/perfum/actions/runs/52188278221/artifacts/18007068322).
- Docker production build, runtime image exclusion checks and synthetic persistent-volume container smoke test passed, including container restart and persisted stock.
- HTTP request-ID middleware is now enabled. Each request receives a generated 128-bit hex `X-Request-ID` response header; caller-supplied IDs are replaced. The tracing span records method and request ID only (not URL/query/body), and the subscriber emits structured JSON logs.
- No Altare service, production database, production traffic, real Telegram token or live deployment was accessed. Staging remains unverified.

## Verified-purchase review protection

- Added additive migration `0004_review_submissions.sql`, which preserves every legacy review row and backfills one reservation per customer/product. Existing duplicate legacy reviews are retained; only the earliest review owns the active reservation.
- New reviews insert the review and reservation in one SQLite transaction. The unique customer/product key rejects a second submission; transaction rollback prevents a rejected duplicate from leaving an orphan review row.
- The reservation references its review with `ON DELETE CASCADE`, so deleting a moderated review releases the reservation.
- Browser E2E now covers delivered-order eligibility, successful verified-purchase review, duplicate rejection, and moderation deletion. Concurrent duplicate-review submissions and later duplicate rejection passed in full CI run 52265867392.



## Expanded browser verification — 2026-12-28

[GitHub Actions run 52264912736](https://github.com/saveoo/perfum/actions/runs/52264912736) completed successfully at commit `4b033034f2a10314b6fa3872adc9803b9a4e9d49`. All seven Playwright desktop/mobile journeys passed, including contact, newsletter, analytics, verified-purchase reviews, duplicate-review protection, moderation deletion, admin CSV exports and customer detail. Rust format, Clippy, unit/integration tests, release build, synthetic SQLite backup/restore, Docker build, Python/database image exclusion, and persistent-volume restart/persistence also passed. [Playwright report artifact](https://github.com/saveoo/perfum/actions/runs/52264912736/artifacts/18038465036).

No Altare service, protected production-like database, real Telegram credential, production traffic or live deployment was used. Staging and cutover remain unverified.


## Latest CI verification — 2026-12-29

[GitHub Actions run 52265867392](https://github.com/saveoo/perfum/actions/runs/52265867392) completed successfully on branch `migration/rust-backend` at commit `fc2ca68b18f550f10d84f0213126d28dbc257be5`. It reran the full workflow after the documentation and E2E updates: Rust formatting, Clippy, Rust tests, release build, JavaScript checks, SQLite backup/restore, all seven Playwright desktop/mobile journeys, Docker production build, Python/database exclusion, and synthetic persistent-volume restart/persistence. The Playwright report is available as [artifact 18036034501](https://github.com/saveoo/perfum/actions/runs/52265867392/artifacts/18036034501).

The review E2E journey submits two review requests concurrently for the same synthetic customer/product and asserts exactly one `201 Created` and one `409 Conflict`, then verifies the accepted review is marked as a verified purchase and a later duplicate is rejected. This is CI evidence only; it does not replace staging verification.

Altare account configuration, protected legacy database migration, actual Telegram delivery, off-host backups, log forwarding, and rollback rehearsal remain unverified. No live or staging service was accessed or changed.
