# Rust migration coverage matrix

This matrix is the compatibility checklist for replacing the current Python HTTP server.
A route is not considered migrated merely because the Rust server starts.

## Public storefront API

| Method | Legacy route | Rust status |
|---|---|---|
| GET | /api/products | Implemented |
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

- [ ] Complete admin business APIs (orders, customers, reports, catalog, coupons, messages, reviews, newsletter, staff, settings).
- [ ] Add login throttling and contract tests for owner/staff/TOTP/role permissions.
- [ ] Test schema compatibility against synthetic legacy schema fixtures.
- [ ] Verify backup and rehearse migration without production data.
- [ ] Browser-test storefront, checkout, account, tracking and admin.
- [ ] Explicit release approval before production cutover.
