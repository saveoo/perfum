# Rust migration coverage matrix

This matrix is the compatibility checklist for replacing the current Python HTTP server.
A route is not considered migrated merely because the Rust server starts.

## Public storefront API

| Method | Legacy route | Rust status |
|---|---|---|
| GET | /api/products | Implemented |
| GET | /product.html?id={id} | Implemented: dynamic SEO title, canonical, Open Graph, Twitter, Product JSON-LD; existing JS hydrates the page |
| GET | /sitemap.xml | Implemented: live active catalog URLs |
| GET | /api/products/{id} | Implemented |
| GET | /api/products/{id}/reviews | Implemented: verified-purchase reviews |
| POST | /api/products/{id}/reviews | Implemented: authenticated delivered-order eligibility |
| GET | /api/settings | Implemented |
| GET | /api/orders/track | Implemented |
| POST | /api/orders | Implemented: transactional stock reservation and coupon checks |
| POST | /api/coupons/validate | Implemented |
| POST | /api/contact | Implemented |
| POST | /api/newsletter | Implemented |
| POST | /api/analytics/event | Implemented: pseudonymous visitor hash and 90-day raw retention |
| Background | Analytics/session maintenance | Implemented: six-hour scheduler, transactional 90-day aggregation, 180-day auth-event retention, expired-session cleanup |
| GET/POST | /api/auth/* | Implemented: legacy customer session compatibility |
| GET | /api/account/orders | Implemented: customer-owned orders only |
| GET | /api/account/security-events | Implemented: customer-owned security history |

## Admin API

| Method | Legacy route | Rust status |
|---|---|---|
| POST | /api/admin/login | Implemented: owner password and staff PBKDF2 + TOTP |
| GET | /api/admin/me | Implemented: authenticated actor and role permissions |
| POST | /api/admin/logout | Implemented: session revocation |
| POST | /api/admin/2fa/setup | Implemented: owner-only TOTP enrollment |
| POST | /api/admin/2fa/verify | Implemented: owner-only TOTP activation |
| ALL | /api/admin/* | Fail-closed authentication/authorization; unimplemented endpoints return 404 |

Admin roles are checked server-side. Unknown roles receive no permissions. All protected admin routes require a live bearer session; staff roles cannot access owner-only routes. Existing Python admin session rows remain readable when their schema matches the legacy server.

## Cutover gates

- [ ] Complete admin business APIs (orders, customers, reports, catalog, coupons, messages, reviews, newsletter, settings, staff read-only listing, and image upload have Rust routes; staff mutations remain intentionally gated pending explicit owner approval; image upload still needs a full browser/storage integration test).
- [ ] Add exhaustive login-throttling and contract tests for owner/staff/TOTP/role permissions.
- [x] Test schema compatibility against synthetic legacy schema fixtures (additive legacy columns/tables, gift-message preservation, status-history backfill, repeated startup).
- [ ] Verify backup and rehearse migration without production data.
- [ ] Browser-test storefront, checkout, account, tracking and admin.
- [ ] Explicit release approval before production cutover.


## Scope and safety notes (2026-12-27)

- The legacy static HTML/CSS/JavaScript remains the storefront and admin UI asset layer. Rust serves these files; this is not a Leptos/SSR migration.
- Newly wired compatibility handlers cover order alerts, auth-event history, audit-log reads, review moderation, and allow-listed store-settings updates. Review deletion and settings writes are audited.
- Staff account creation, role changes, activation, and password resets are intentionally not migrated in this pass because they alter employee identities and privileges; obtain explicit owner approval before implementing them.
- Image upload is implemented using the legacy `dataUrl` contract, 5 MiB cap, JPEG/PNG/WebP signature matching, generated filenames, canonicalized storage path, and audit event. Its decoder has synthetic unit tests; verify full file persistence and public static serving in staging before production cutover.
- No production database was read or migrated. Compatibility must be tested against synthetic fixtures before any data migration or production cutover.
- A SQLite file is present in the repository tree. Its contents were deliberately not fetched or inspected. Remove it from version control only through a separately reviewed data-handling change after confirming the canonical production database and backup strategy; never delete the live database as part of this source migration.


## Recently added implementation details

- Product HTML is now rendered by Axum from the active SQLite catalog record. It does not replace the existing product page UI or its JavaScript behavior.
- The sitemap is generated from non-archived products; robots.txt remains served from the static asset directory.
- A Tokio maintenance task runs every six hours. It removes expired customer/admin sessions and auth events older than 180 days. Analytics older than 90 days are aggregated transactionally into daily totals and removed only after those totals are written.
- Analytics cleanup acquires SQLite's writer reservation before selecting expired events, preventing concurrent maintenance calls from double-counting the same events.
- Verified by GitHub Actions on 2026-12-27: rustfmt check, Clippy with `-D warnings`, all Rust tests, and release build passed.
- Telegram delivery, staff mutations, image upload, and browser E2E remain cutover blockers.


## Latest quality-gate result

The Rust CI run passed formatting, Clippy, tests, and release compilation. This does not establish Docker image success, real legacy database compatibility, browser E2E, notification delivery, or production readiness.


## Notification and upload status

- New-order Telegram alerts are enqueued transactionally in SQLite and delivered by a background worker using the legacy environment variable names. Retries use bounded exponential backoff; stale processing rows are recovered after restart. Delivery is at-least-once, and actual staging delivery still needs verification.
- Product image upload is implemented through the legacy `dataUrl` JSON contract. The endpoint is protected by the catalog-write permission, the body limit is 8 MB, and decoded image bytes are capped at 5 MiB with MIME/signature matching. End-to-end storage and static retrieval still need staging verification.
- Staff listing is implemented for owners only. Employee account creation/update remains gated pending explicit owner approval.
- Analytics cleanup uses the actual Africa/Cairo timezone rules for seasonal cutoffs.


## Order idempotency

| Component | Status |
|---|---|
| Checkout idempotency key | Implemented; persisted in session storage until a definitive response |
| Request fingerprint | Implemented with SHA-256; key reuse with different payload is rejected |
| Transactional ledger | Implemented in Rust; order, stock changes, status history, and replay response commit atomically |
| SQLite schema migration | Additive migrations `0001`–`0004` applied automatically at startup; rehearse against a protected backup before cutover |
| Production rollout | Not performed; startup applies it automatically; rehearse startup and checkout against a protected backup before cutover |


## Frontend/API contract audit (2026-12-27)

- Reviewed all storefront/account/checkout/tracking/contact/analytics JavaScript and the admin dashboard API references against the Axum route table.
- All currently referenced public storefront and customer-account API paths have corresponding Rust routes.
- Admin dashboard reads and writes map to Rust routes. Staff creation and activation controls were removed from the dashboard; the staff directory is explicitly read-only until account/privilege changes receive separate owner approval.
- The UI remains the existing HTML/CSS/JavaScript asset set served by Rust. No frontend asset inspected in this audit contains a Python server URL or Python startup instruction.


## Legacy SQLite schema compatibility

| Legacy Python init_db behavior | Rust status |
|---|---|
| Required core table validation | Implemented; refuses blank/unrelated DB files |
| Missing orders/products/coupons/messages/reviews/admin-session columns | Implemented through idempotent additive ALTER TABLE checks |
| Analytics/admin/history auxiliary tables | Implemented with CREATE TABLE IF NOT EXISTS |
| Legacy gift-message extraction | Implemented transactionally while preserving remaining order notes |
| Initial order-status history backfill | Implemented once per order |
| Expired session/auth cleanup | Rust scheduled maintenance handles expiry/retention |
| Seed products/coupons on empty DB | Intentionally not copied; prevents accidental demo data injection |


## Durable notifications

| Component | Rust status |
|---|---|
| Transactional enqueue | Implemented; outbox row commits with the order |
| Persistent queue | Implemented in `0003_notification_outbox.sql` |
| Retry policy | Implemented; three HTTP attempts per worker pass and up to eight persisted attempts with exponential backoff |
| Crash recovery | Implemented; stale processing claims are eligible again after five minutes |
| Delivery semantics | At-least-once; a rare duplicate is possible if Telegram accepts a message immediately before process failure |
| Staging verification | Pending real Telegram credentials and a controlled test order |


## Requested features not present in the legacy Python API

| Requested capability | Current finding | Status / dependency |
|---|---|---|
| Customer password recovery | No legacy reset endpoint or mail-delivery flow exists in `server.py` or `account.html`. | Not implemented. Requires a verified email provider/configuration, token-expiry and abuse controls, and a separately approved authentication-flow change. Existing login/password hashes remain untouched. |
| Customer profile editing | No legacy profile-update endpoint or UI exists. | Not implemented; new product functionality rather than a compatibility migration. |
| Saved customer addresses | No legacy address-book table or API exists. | Not implemented; requires a new customer-owned schema/API/UI and ownership tests. |


## Latest additions — synthetic compatibility and frontend static checks

- Added Rust integration tests that construct an isolated legacy-shaped SQLite database in memory, apply the real Rust startup migrations, and verify preservation of existing product stock, coupons, order status, and order records.
- The compatibility test checks loss-preserving extraction of the legacy gift message and ensures a second migration pass does not duplicate order history.
- Added Node.js syntax validation for the existing storefront JavaScript assets and inline JavaScript embedded in HTML pages to the Rust CI workflow. This checks that the static frontend remains parseable while served by Axum; it is not a browser E2E test.
- CI run for the new synthetic migration tests: formatting, Clippy, and the test suite have passed; release/container steps are still running at the time of this update.

## Admin API compatibility and test matrix — 2026-12-28

"Tested" means an automated test actually exercised the behavior. "Implemented" means the Rust route exists but this run did not exercise it. Employee mutations are intentionally withheld pending owner approval.

| Legacy Python endpoint | Rust endpoint | Compatibility / coverage | Status |
|---|---|---|---|
| `GET /api/admin/summary` | Same | Dashboard data after synthetic admin login | Browser verified |
| `GET /api/admin/me` | Same | Admin session bootstrap | Tested indirectly |
| `GET /api/admin/orders` | Same | List, blank date filters, synthetic order data | Tested |
| `GET /api/admin/orders/{id}` | Same | Synthetic order details | Tested |
| `PATCH /api/admin/orders/{id}` | Same | Synthetic status change | Tested |
| `POST /api/admin/orders/{id}/notes` | Same | Internal note persisted/read back | Tested |
| `GET /api/admin/orders/export` | Same | CSV response, content type and export columns exercised by Playwright | Browser verified |
| `GET /api/admin/orders/alerts` | Same | Endpoint response exercised by Playwright | Browser verified |
| `GET/POST /api/admin/products` | Same | List and synthetic creation | Tested |
| `PATCH/DELETE /api/admin/products/{id}` | Same | Synthetic edit/archive | Tested |
| `POST /api/admin/upload` | Same | Synthetic image upload/read; spoofed MIME rejected | Tested |
| `GET /api/admin/customers` | Same | Listing; no password/session/TOTP secrets returned | Tested |
| `GET /api/admin/customers/{phone}` | Same | Customer detail and associated order list exercised by Playwright | Browser verified |
| `GET /api/admin/customers/export` | Same | CSV response, content type and export columns exercised by Playwright | Browser verified |
| `GET/POST /api/admin/coupons` | Same | Listing and synthetic creation | Tested |
| `PATCH/DELETE /api/admin/coupons/{code}` | Same | Synthetic update/delete | Tested |
| `GET /api/admin/messages` | Same | List page and endpoint | Browser verified |
| `PATCH/DELETE /api/admin/messages/{id}` | Same | Synthetic message status update and deletion exercised by Playwright | Browser verified |
| `GET /api/admin/newsletter` | Same | List page and endpoint | Browser verified |
| `GET /api/admin/newsletter/export` | Same | CSV content includes the synthetic subscriber | Browser verified |
| `DELETE /api/admin/newsletter/{id}` | Same | Synthetic subscriber deletion exercised by Playwright | Browser verified |
| `GET /api/admin/reviews` | Same | List page and endpoint | Browser verified |
| `DELETE /api/admin/reviews/{id}` | Same | Browser verifies moderation deletion and reservation release | Browser verified |
| `GET /api/admin/reports` | Same | Synthetic reports page/data | Browser verified |
| `GET /api/admin/analytics` | Same | Synthetic analytics page/data | Browser verified |
| `GET /api/admin/audit-log` | Same | Audit page and endpoint; role denial tested | Browser verified |
| `GET /api/admin/auth-events` | Same | Auth-event page and endpoint | Browser verified |
| `GET /api/admin/staff` | Same | Listing only; role denial tested | Tested |
| `POST /api/admin/staff` | No Rust route | Employee creation withheld | Pending approval / Not implemented |
| `PATCH /api/admin/staff/{id}` | No Rust route | Role/activation changes withheld | Pending approval / Not implemented |
| `POST /api/admin/2fa/setup` | Same | Role denial tested; no TOTP mutation | Pending approval |
| `POST /api/admin/2fa/verify` | Same | Route exists; not exercised | Pending approval |
| `PATCH /api/admin/settings` | Same | Settings mutation route exists; not exercised | Implemented |
| `GET /api/settings` | Same | Public settings used by storefront | Browser verified |

### Evidence and remaining gates

- Fully successful run: [52186370152](https://github.com/saveoo/perfum/actions/runs/52186370152).
- Playwright: six tests passed on Chromium desktop/mobile. [Report artifact](https://github.com/saveoo/perfum/actions/runs/52186370152/artifacts/18006587081).
- HTTP role-boundary coverage was added in run 52186912582; the full workflow, including Docker verification, completed successfully.
- SQLite backup/restore/retention and Docker synthetic-volume restart/persistence checks passed in run 52186370152.

This is not a complete equivalence certification. Export filters and every CSV edge case, admin settings writes, TOTP mutation, employee writes, Altare staging, protected production-like migration, real Telegram delivery and rollback rehearsal remain unverified.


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


## Admin export and customer-detail E2E addendum — 2026-12-28

Playwright coverage was extended to exercise the admin orders CSV export, customers CSV export, and customer detail endpoint (including its associated order list) using the synthetic browser fixture. These new browser assertions passed in the E2E step of [CI run 52239018363](https://github.com/saveoo/perfum/actions/runs/52239018363) at commit `d5b8152f352f10734b62ec66abff9b6188edb55c`. The full workflow subsequently completed successfully, including the Docker build, runtime-image exclusion check, and synthetic persistent-volume restart/persistence test.

This adds coverage for those three routes only. It does not certify all export filters, every CSV data edge case, Altare staging, production schema compatibility, or a live cutover.


## Review submission migration and E2E update — 2026-12-28

Migration `0004_review_submissions.sql` adds a separate unique reservation per customer/product. Existing review rows, including legacy duplicates, are preserved; the earliest historical review receives the reservation. New review creation writes the review and reservation in one transaction. Moderation deletion cascades the reservation. The new Playwright journey covers delivered-order eligibility, verified-purchase submission, duplicate rejection, contact intake, newsletter validation/idempotency, analytics event acceptance, and review deletion. The first CI attempt exposed missing uniqueness enforcement and shared-fixture stock depletion; both are addressed in the branch. The updated tests passed in [full CI run 52264912736](https://github.com/saveoo/perfum/actions/runs/52264912736) at commit `4b033034f2a10314b6fa3872adc9803b9a4e9d49`. All seven Playwright desktop/mobile tests passed; Rust format, Clippy, tests, release build, SQLite backup/restore, Docker build, runtime-image exclusion and synthetic-volume restart/persistence checks also passed. [Playwright artifact](https://github.com/saveoo/perfum/actions/runs/52264912736/artifacts/18038465036). Altare and production staging remain unverified.


## Full CI verification — 2026-12-28

[Run 52264912736](https://github.com/saveoo/perfum/actions/runs/52264912736) completed successfully at `4b033034f2a10314b6fa3872adc9803b9a4e9d49`. It verifies migration 0004, legacy duplicate-review preservation, duplicate-review rejection, reservation release after moderation deletion, contact/newsletter/analytics flows, admin exports and customer detail, the shared-fixture stock fix, all seven browser tests, Docker image exclusion and persistent-volume restart. This remains CI verification, not Altare staging or production migration approval.


## Latest CI verification — 2026-12-29

[GitHub Actions run 52265867392](https://github.com/saveoo/perfum/actions/runs/52265867392) completed successfully on branch `migration/rust-backend` at commit `fc2ca68b18f550f10d84f0213126d28dbc257be5`. It reran the full workflow after the documentation and E2E updates: Rust formatting, Clippy, Rust tests, release build, JavaScript checks, SQLite backup/restore, all seven Playwright desktop/mobile journeys, Docker production build, Python/database exclusion, and synthetic persistent-volume restart/persistence. The Playwright report is available as [artifact 18036034501](https://github.com/saveoo/perfum/actions/runs/52265867392/artifacts/18036034501).

The review E2E journey submits two review requests concurrently for the same synthetic customer/product and asserts exactly one `201 Created` and one `409 Conflict`, then verifies the accepted review is marked as a verified purchase and a later duplicate is rejected. This is CI evidence only; it does not replace staging verification.

Altare account configuration, protected legacy database migration, actual Telegram delivery, off-host backups, log forwarding, and rollback rehearsal remain unverified. No live or staging service was accessed or changed.
