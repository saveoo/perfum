# Saja legacy feature inventory — Rust cutover

Snapshot: 2026-12-27, branch `migration/rust-backend`.

This inventory was built from the legacy Python handlers, JavaScript API calls, HTML pages, Rust router/services, and CI/deployment files. The SQLite database file was excluded from inspection; no production data was read.

## Frontend pages and assets

| Area | Legacy files | Rust status |
|---|---|---|
| Home | `index.html` | Served as a static asset by Axum |
| Catalog | `shop.html` | Served; product API in Rust |
| Product detail | `product.html` | Served; product/review APIs in Rust; dynamic Python SEO rendering is not yet replaced |
| Cart and checkout | `checkout.html` | Static UI; Rust order creation and coupon validation |
| Customer account | `account.html`, `account-nav.js` | Static UI; Rust login/session/orders/security-event APIs |
| Order tracking | `track.html` | Static UI; Rust tracking API |
| Quiz | `quiz.html` | Static UI; confirm any server-side/persistent quiz behavior before cutover |
| Contact | `contact.html` | Static UI; Rust message API |
| Brand/content | `about.html`, `shipping.html`, `privacy.html`, `terms.html` | Served as static assets |
| Admin | `admin.html` | Static UI; only wired Rust admin APIs are migrated |
| Shared presentation | `styles.css`, `app.js`, `storefront-v2.js`, `analytics.js` | Static assets served by Axum; JavaScript remains JavaScript, not Rust/Leptos |

## Legacy server capabilities discovered

The Python server contains handlers for:

- Public catalog, product detail, product reviews, settings, order creation, coupon validation, order tracking, contact, newsletter, and analytics events.
- Customer registration, login, logout, current session, account orders, and security events.
- Admin login/logout, TOTP setup/verification, current actor/permissions, dashboard summary, orders, order details/status/history, internal order notes, order alerts, order export, customers and customer detail, reports, analytics, staff management, audit log, auth events, newsletter, messages, reviews, coupons, products, settings, and image upload.
- Shared business logic for price/stock/coupon/shipping calculations, order notifications, audit records, analytics retention/aggregation, password hashing, TOTP, image-signature validation, static file serving, and dynamic product SEO markup.

The legacy handler names include `handle_list_products`, `handle_get_product`, `handle_list_reviews`, `handle_create_review`, `handle_customer_register`, `handle_customer_login`, `handle_customer_logout`, `handle_customer_orders`, `handle_customer_security_events`, `handle_validate_coupon`, `handle_create_order`, `handle_track_order`, `handle_admin_login`, `handle_admin_orders`, `handle_admin_order_detail`, `handle_update_order`, `handle_admin_customers`, `handle_admin_reports`, `handle_admin_analytics`, `handle_admin_staff_list`, `handle_admin_staff_create`, `handle_admin_staff_update`, `handle_admin_audit_log`, `handle_admin_auth_events`, `handle_admin_totp_setup`, `handle_admin_totp_verify`, `handle_admin_newsletter`, `handle_admin_messages`, `handle_admin_reviews`, `handle_admin_coupons`, `handle_admin_products`, `handle_update_settings`, `handle_upload_image`, `notify_telegram`, `aggregate_expired_analytics`, and `render_product_seo`.

## Database entities found in Python schema declarations

`products`, `users`, `customer_sessions`, `auth_events`, `orders`, `coupons`, `reviews`, `messages`, `newsletter`, `admin_sessions`, `admin_users`, `admin_audit_log`, `analytics_events`, `analytics_daily`, `analytics_meta`, `admin_totp_settings`, `settings`, `order_status_history`, and `order_internal_notes`.

The production schema may include additive columns and indexes beyond the declarations in this source snapshot. Reconstruct and test the complete schema using synthetic fixtures; do not infer it from or open the committed database file.

## API and cutover gaps

### Implemented in Rust (source-level; CI result still required)

- Public products/list/detail, reviews, settings, order tracking, transactional order creation, coupon validation, contact, newsletter, and analytics events.
- Customer registration/login/logout/current session, customer-owned order listing, and customer-owned security-event history.
- Admin login/logout/current actor, owner TOTP setup/verification, dashboard summary, orders/list/detail/status/notes/export, customers/list/detail/export, reports, analytics, products CRUD/archive, coupons CRUD, messages, newsletter, order alerts, auth-event history, audit-log reads, review listing/deletion, and allow-listed settings updates.
- Admin review deletion and settings changes are written with audit records.
- The Rust admin login now accepts the legacy `SAJA_ADMIN_PASS` environment variable as a fallback to `ADMIN_PASSWORD`.

### Not yet migrated or not proven

- Admin employee list/create/update: deliberately pending because creating employees, changing roles, activation, or passwords changes account access and requires explicit owner approval.
- Admin image upload: pending secure Rust implementation (file signature, size, storage path, collision resistance, and static URL checks).
- Telegram order notifications: legacy implementation exists; equivalent Rust delivery/retry/secret handling is not present. The Rust order path does not yet enqueue or deliver Telegram alerts.
- Background maintenance: Rust now runs a six-hour Tokio maintenance task for 90-day analytics aggregation, 180-day auth-event retention, and expired customer/admin session cleanup. Analytics aggregation reserves the SQLite writer before reading and deletes source rows in the same transaction to prevent concurrent double counting; the maintenance behavior has unit coverage, pending CI confirmation.
- Dynamic per-product SEO: Rust now serves `/product.html?id=...` from the active product record, preserving the existing static page and storefront JavaScript while rendering title, description, canonical, Open Graph, Twitter metadata, and Product JSON-LD. `/sitemap.xml` is generated from active database products; `robots.txt` remains a static asset. SEO unit tests are added and passed in GitHub Actions (format, Clippy, full test suite, and release build).
- Customer password reset, profile editing, and saved-address management were not found as dedicated API handlers in the inspected Python server. They are not legacy endpoints to port, but remain unmet items if required in the new product scope.
- Leptos SSR/hydration has not been adopted. Existing HTML/CSS/JS are static assets; that is acceptable as a transitional frontend, but must not be described as a Rust frontend rewrite.
- Browser end-to-end coverage, concurrency stress, real Altare-like deployment rehearsal, backup/restore rehearsal, and monitoring/alerting remain outstanding.
- Existing `saja-perfumes/render.yaml` still specifies Python. No production deployment or cutover has been performed.

## Security and data handling

- Do not change customer credential formats, owner password, employee accounts, TOTP enrollment, or production sessions as part of this code-only phase.
- The repository tree currently contains `saja-perfumes/saja.db`. Its bytes were not retrieved. Treat this as a repository hygiene/security incident to review separately; do not delete it or rewrite Git history during this migration task.
- Never run schema-changing SQL against the live database in this phase.


## Verification update

The GitHub Actions Rust quality gate completed successfully on 2026-12-27: rustfmt verification, Clippy with warnings denied, all Rust tests, and release compilation. The successful run is linked from the migration branch Actions page. This is source/build verification only; it does not replace browser E2E, a Docker image build, Altare staging rehearsal, or production data compatibility testing.
