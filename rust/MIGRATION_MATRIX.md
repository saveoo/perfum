# Rust migration coverage matrix

This matrix is the compatibility checklist for replacing the current Python HTTP server.
The legacy routes and response shapes are taken from the current server implementation.
A route is not considered migrated merely because the Rust server starts.

## Public storefront API

| Method | Legacy route | Rust status |
|---|---|---|
| GET | /api/products | Implemented: filtering by category and text; legacy response envelope |
| GET | /api/products/{id} | Implemented: legacy product response envelope |
| GET | /api/products/{id}/reviews | Pending: public reviews and eligibility |
| POST | /api/products/{id}/reviews | Pending: authenticated verified-purchase review |
| GET | /api/settings | Implemented: legacy settings envelope and defaults |
| GET | /api/orders/track | Implemented: order ID + normalized Egyptian phone |
| POST | /api/orders | Pending: transactional stock reservation, coupon usage, history, optional customer session |
| POST | /api/coupons/validate | Pending: expiry and usage-limit validation |
| POST | /api/contact | Implemented |
| POST | /api/newsletter | Implemented |
| POST | /api/analytics/event | Pending: privacy-preserving visitor token and retention policy |
| GET | /api/auth/me | Implemented: legacy cookie/session compatibility |
| POST | /api/auth/register | Implemented: legacy PBKDF2 format and session cookie |
| POST | /api/auth/login | Implemented: rate limiting and session compatibility |
| POST | /api/auth/logout | Implemented |
| GET | /api/account/orders | Implemented: customer-owned orders only |
| GET | /api/account/security-events | Implemented: customer-owned security history |

## Admin API

| Method | Legacy route | Rust status |
|---|---|---|
| GET | /api/admin/summary | Pending |
| GET | /api/admin/orders | Pending: filtering and pagination |
| GET | /api/admin/orders/export | Pending: safe CSV formula escaping |
| GET | /api/admin/orders/alerts | Pending |
| GET | /api/admin/orders/{id} | Pending: order details, status history and internal notes |
| POST | /api/admin/orders/{id}/notes | Pending |
| PATCH | /api/admin/orders/{id} | Pending: status transition and history |
| GET | /api/admin/customers | Pending: search and pagination |
| GET | /api/admin/customers/{phone} | Pending |
| GET | /api/admin/reports | Pending: date windows and Cairo timezone |
| GET | /api/admin/analytics | Pending: 90-day raw event retention |
| GET | /api/admin/products | Pending |
| POST | /api/admin/products | Pending |
| PATCH | /api/admin/products/{id} | Pending |
| DELETE | /api/admin/products/{id} | Pending: archive only, never physical delete |
| POST | /api/admin/upload | Pending: image signature validation and size limits |
| GET/POST/PATCH/DELETE | /api/admin/coupons and /{code} | Pending |
| GET/PATCH/DELETE | /api/admin/messages and /{id} | Pending |
| GET/DELETE | /api/admin/reviews and /{id} | Pending |
| GET/DELETE | /api/admin/newsletter and /{id} | Pending |
| GET | /api/admin/auth-events | Pending |
| GET | /api/admin/me | Pending: role and permission response |
| GET/POST/PATCH | /api/admin/staff and /{id} | Pending: server-side role enforcement |
| GET | /api/admin/audit-log | Pending |
| POST | /api/admin/2fa/setup | Pending: TOTP enrollment |
| POST | /api/admin/2fa/verify | Pending |
| POST | /api/admin/login | Pending: rate limiting, owner/staff sessions and TOTP |
| POST | /api/admin/logout | Pending |
| PATCH | /api/admin/settings | Pending |

## Cutover gates

- [ ] Every legacy route above has an implementation and a contract test.
- [ ] Customer and admin cookie/session behavior is compatible; no silent logout.
- [ ] Staff roles, fail-closed authorization, TOTP and audit logging are tested.
- [ ] Order creation is transactional and stock/coupon limits cannot race.
- [ ] SQLite migrations pass against synthetic old and current schema fixtures.
- [ ] Existing production data has a verified backup and a rehearsed migration plan.
- [ ] Storefront, checkout, account, tracking and admin are browser-tested on desktop/mobile.
- [ ] Production deployment is switched only after explicit release approval.
