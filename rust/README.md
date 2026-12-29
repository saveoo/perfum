# سَجَى — Rust migration

هذا المجلد هو مسار التحويل التدريجي إلى Rust داخل المستودع نفسه. يتطور التنفيذ عبر خادم
Axum يتصل بقاعدة SQLite الحالية، وينفذ واجهات المتجر والإدارة المنقولة مع الحفاظ على عقودها، ويقدّم الملفات العامة الحالية كما هي. لا يزال
خادم Python هو مسار الإنتاج الحالي إلى أن تكتمل تغطية الوظائف والاختبارات ويُعتمد التحويل.

## الحالة الحالية

- [x] خادم Axum مع graceful shutdown وسجلات تشغيل.
- [x] اتصال SQLx/SQLite بقاعدة موجودة فقط؛ يرفض إنشاء قاعدة فارغة تلقائياً.
- [x] فحص health/readiness.
- [x] قراءة كتالوج المنتجات للعامة مع احترام الأرشفة عند وجود عمودها.
- [x] تقديم ملفات المتجر الحالية من مجلد saja-perfumes دون إعادة تصميمها أو حذفها.
- [x] قراءة إعدادات المتجر العامة وتتبع الطلب بالرقم والهاتف.
- [x] استقبال رسائل التواصل واشتراكات النشرة البريدية.
- [x] تسجيل العملاء ودخولهم وخروجهم وجلساتهم وسجل أمان الحساب بصيغة كلمة المرور القديمة.
- [x] اختبار readiness السلبي عند تعذر الوصول إلى SQLite، واختبار تزامن عمليتي Checkout على ملف SQLite فعلي.
- [x] اختبارات API وكتالوج بقاعدة SQLite مؤقتة اصطناعية.
- [x] نقل واجهات API الأساسية والمتجر والطلبات ولوحة التحكم التي لا تتطلب تغيير حسابات الموظفين.
- [x] SEO ديناميكي لصفحات المنتجات وخريطة موقع من قاعدة البيانات.
- [x] صيانة دورية للتحليلات والجلسات وسجلات المصادقة.
- [x] مصادقة العملاء والإدارة والجلسات وTOTP والصلاحيات الأساسية في Rust؛ تبقى اختبارات التوافق الشاملة مطلوبة.
- [x] ترحيلات SQLite إضافية متوافقة، مع اختبارات قاعدة قديمة اصطناعية وإعادة التشغيل بأمان.
- [x] تشغيل الواجهة الحالية HTML/CSS/JavaScript من Axum دون Python وقت تشغيل Rust؛ إعادة كتابتها بـ Leptos/SSR ليست شرطًا للتحويل.
- [x] اختبارات متصفح E2E أساسية على Chromium desktop/mobile بقاعدة اصطناعية؛ التغطية الشاملة للإدارة ونموذج Checkout ما زالت مطلوبة.
- [x] اختبار آلي للنسخ الاحتياطي والاستعادة والاحتفاظ بنسخ SQLite اصطناعية في CI.
- [ ] تدريب نشر واستعادة على بيئة Altare staging بقرص دائم ونسخة محمية قبل تحويل الإنتاج.

## المتطلبات

- Rust stable وCargo.
- قاعدة SQLite الحالية خارج Git، أو نسخة اختبار اصطناعية.
- لا تضع كلمات المرور أو مفاتيح Telegram أو ملفات البيئة في المستودع.

## تشغيل محلي

من جذر المستودع:

    cd rust
    cp .env.example .env
    set -a
    . ./.env
    set +a
    cargo run

في PowerShell يمكن ضبط المتغيرات يدوياً بدلاً من أمر set -a.
يتوقع الإعداد الافتراضي وجود saja-perfumes/saja.db؛ إذا لم تكن القاعدة موجودة
فسيتوقف الخادم بدلاً من إنشاء قاعدة فارغة. يمكن تغيير المسار عبر SAJA_DB_PATH.

- المتجر: http://localhost:8000/
- فحص الخدمة: http://localhost:8000/api/health
- فحص قاعدة البيانات: http://localhost:8000/api/ready
- كتالوج عام: http://localhost:8000/api/storefront/products

## النسخ الاحتياطي والاستعادة (SQLite)

يوجد سكربت تشغيلي مستقل لا يعتمد على Python:

- إنشاء نسخة متسقة باستخدام SQLite Online Backup API عبر أمر `.backup`، بما يتعامل مع WAL دون نسخ ملف قاعدة البيانات الخام أثناء الكتابة.
- التحقق من `PRAGMA integrity_check` قبل اعتماد النسخة وبعد الاستعادة.
- تخزين النسخ في مجلد خارج شجرة Git، مع صلاحيات مقيدة وملف بيانات وصفية للحجم والتوقيت.
- الاحتفاظ الافتراضي بآخر 14 نسخة.
- الاستعادة إلى مسار جديد فقط؛ يرفض السكربت الكتابة فوق قاعدة موجودة.

مثال (نفّذه على قاعدة اختبار أو نسخة محمية مصرح بها فقط):

```sh
bash rust/scripts/sqlite-backup.sh backup /path/to/saja.db /mnt/secure-backups 14
bash rust/scripts/sqlite-backup.sh restore /mnt/secure-backups/saja-YYYYMMDDTHHMMSSZ.sqlite /mnt/restore-test/saja.db
```

اختبار اصطناعي آلي: `bash rust/scripts/test-sqlite-backup.sh`. يجب تشغيله في CI قبل اعتبار آلية النسخ مختبرة. لا تستخدم مجلد المستودع أو صورة Docker لحفظ النسخ، ولا تختبر الاستعادة على قاعدة الإنتاج.

## أمان البيانات

- لا تقرأ قاعدة الإنتاج أو تنسخها إلى Git أثناء التطوير.
- لا تشغّل أي ترحيل على قاعدة الإنتاج في هذه المرحلة.
- لا يُسمح بتسجيل محتويات الطلبات أو بيانات العملاء في سجلات التطبيق.
- قاعدة SQLite وأسرار البيئة والنسخ الاحتياطية مستثناة من Git.
- لا تغيّر آلية دخول العملاء أو المدير أثناء مرحلة نقل الكتالوج.

## خطة استكمال التحويل

تُنقل المجالات على شرائح رأسية: المنتجات، الطلبات وإنشاء الطلب والتحقق الذري من الكوبون،
العملاء والجلسات، الرسائل والنشرة، التقارير والتحليلات، ثم إدارة الموظفين والتدقيق وTOTP.
تُختبر كل شريحة على قاعدة اصطناعية، مع الحفاظ على أسماء الحقول وعقود JSON التي تعتمد عليها
واجهة المتجر الحالية. لا يصبح Rust خادم الإنتاج قبل اكتمال هذه القائمة ومراجعة الترحيل.


## Admin compatibility update (2026-12-27)

Rust now also serves the legacy admin order-alert, authentication-event, audit-log, review moderation, and store-settings endpoints. Review deletions and settings updates create audit records. Staff-account mutations remain explicitly pending; the existing admin UI must not treat employee creation, role changes, activation, or password resets as migrated. Image upload is implemented with the safeguards described below. The static HTML/CSS/JavaScript interface is still served as assets by Axum, so the frontend has not been rewritten in Leptos and does not require Python at runtime when the Rust server is used. This is a transitional state, not a production cutover approval.




## Browser E2E tests

The Playwright suite lives in `rust/e2e` and uses a disposable SQLite database plus a synthetic administrator password. It does not read the repository's database or contact production services.

On a machine with the Rust release binary, SQLite CLI, Node.js 22, and Playwright Chromium installed:

```sh
cd rust/e2e
npm install --no-audit --no-fund
npx playwright install chromium
npm test
```

The suite runs a desktop Chromium journey and a separate iPhone-sized Chromium emulation journey. Screenshots, video, traces, and the HTML report are generated on failures and uploaded by CI. Current coverage is intentionally a baseline and must be expanded for full admin module and checkout-form acceptance.

## SEO and background maintenance update (2026-12-27)

- `GET /product.html?id=...` now renders the existing product HTML with product-specific title, meta description, canonical URL, Open Graph/Twitter tags, and schema.org Product JSON-LD from the active database record.
- `GET /sitemap.xml` now emits the public static pages plus all non-archived product URLs from SQLite. `robots.txt` remains a static file.
- Tokio runs database maintenance every six hours: aggregate/delete analytics older than 90 days transactionally, remove expired customer/admin sessions, and retain auth events for 180 days.
- Analytics aggregation obtains the SQLite writer reservation before selecting rows, then writes daily totals and deletes raw events in one transaction to avoid concurrent duplicate aggregation.
- Telegram outbox processing and secure image upload are implemented in source; delivery to the real Telegram service still needs staging verification. Staff-account mutations and deployment rehearsal remain outstanding. The baseline Playwright suite runs against a disposable Rust server but does not yet cover every admin/storefront interaction. Do not cut over production.


## Admin, notifications, and image storage update (2026-12-27)

- Owner-only read access to the employee directory is migrated; password hashes and TOTP secrets are never returned. Employee account mutations remain gated.
- The legacy product-image data URL upload contract is implemented in Rust with a 5 MiB file cap, signature verification, safe canonical storage, collision-resistant names, and audit records.
- New orders enqueue a durable Telegram notification row in the same SQLite transaction. A background worker retries with bounded exponential backoff and recovers stale claims after restart; actual delivery still requires staging verification.
- Cairo date cutoffs use the Africa/Cairo timezone database, including winter and summer offsets.
- CI includes Rust formatting, Clippy, tests, release compilation, and Docker image build. A smoke check verifies that the runtime image excludes the Python server and SQLite database file.


## Current migration status — 2026-12-27

The Rust service now includes the legacy admin read/write routes described in `FEATURE_INVENTORY.md`, transactional order idempotency, an additive SQLite compatibility migration, durable Telegram notification outbox processing, image upload, product SEO rendering, sitemap generation, and scheduled analytics/session maintenance.

The successful CI run [52066861046](https://github.com/saveoo/perfum/actions/runs/52066861046) passed Rust formatting, Clippy with warnings denied, the complete Rust test suite, release compilation, synthetic SQLite backup/restore/retention, Playwright Chromium desktop/mobile baseline journeys, Docker image construction, and a container check that Python and SQLite data files are excluded from the runtime image. Synthetic legacy-database migration tests, storefront JavaScript syntax checks, and a file-backed concurrent-checkout test are included in the gate. The Playwright artifact is available [here](https://github.com/saveoo/perfum/actions/runs/52066861046/artifacts/17959001077).

The browser interface remains the existing HTML/CSS/JavaScript assets served by Axum. It is not a Leptos rewrite. The browser suite is baseline coverage, not full acceptance coverage for all admin modules or every checkout interaction. No production deployment, live-database migration, real Telegram delivery check, protected production-like backup/restore rehearsal, or Altare staging/cutover has been performed. Do not switch production to Rust until those gates and owner decisions are complete.

The old Python service remains in the repository as the rollback implementation. It is not copied into the Rust production image and is not needed by the Rust server at runtime.

## Latest verified migration evidence — 2026-12-28

[CI run 52186370152](https://github.com/saveoo/perfum/actions/runs/52186370152) completed successfully at commit `adff9db434d688591ed5192426c3330362a6ac6f`. It passed Rust formatting, Clippy, tests and release compilation; synthetic SQLite backup/restore/retention; six Playwright Chromium desktop/mobile tests; Docker production build; runtime image checks for absence of Python and embedded databases; and a synthetic-volume container smoke test that verified readiness, static pages, product API, order creation, admin login/summary, restart and stock persistence.

The Playwright report is available as [saja-playwright-e2e](https://github.com/saveoo/perfum/actions/runs/52186370152/artifacts/18006587081). A subsequent run (52186912582) completed successfully with the HTTP-level admin role-boundary test and all Docker verification stages.

This is **CI and local-container verification**, not Altare staging verification. No live database, real Telegram credential, production traffic or production deployment was used. The old Python service and Render configuration remain intact for rollback. Do not switch the live service until protected staging migration/restore, rollback rehearsal, Altare configuration verification and owner approval are complete.

The browser suite is meaningful but not exhaustive. Employee mutations are intentionally excluded; export operations, several message/newsletter/review/settings mutations, TOTP flows and broader security-negative cases remain to be tested or approved.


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


## Verified-purchase review migration — 2026-12-28

Rust startup applies `0004_review_submissions.sql` after ensuring legacy review columns. The additive reservation ledger enforces one active review per customer/product while preserving every existing review row, including historical duplicates. Review creation and reservation are transactional; deleting a moderated review releases its reservation. The expanded Playwright suite exercises verified-purchase eligibility, duplicate rejection, contact, newsletter, analytics and moderation behavior. These fixes passed the full CI gate in run 52264912736.


## Expanded CI verification — 2026-12-28

[GitHub Actions run 52264912736](https://github.com/saveoo/perfum/actions/runs/52264912736) completed successfully at commit `4b033034f2a10314b6fa3872adc9803b9a4e9d49`. All seven Playwright desktop/mobile tests passed, along with Rust format, Clippy, unit/integration tests, release build, SQLite backup/restore, Docker production build, runtime image exclusion and synthetic persistent-volume restart/persistence. [Playwright artifact](https://github.com/saveoo/perfum/actions/runs/52264912736/artifacts/18038465036).

This is still CI verification only. Altare configuration, protected legacy-database migration/restore, actual Telegram delivery, provider backups/log forwarding and rollback rehearsal have not been performed. Do not switch production based on CI alone.


## Latest CI verification — 2026-12-29

[GitHub Actions run 52265867392](https://github.com/saveoo/perfum/actions/runs/52265867392) completed successfully on branch `migration/rust-backend` at commit `fc2ca68b18f550f10d84f0213126d28dbc257be5`. It reran the full workflow after the documentation and E2E updates: Rust formatting, Clippy, Rust tests, release build, JavaScript checks, SQLite backup/restore, all seven Playwright desktop/mobile journeys, Docker production build, Python/database exclusion, and synthetic persistent-volume restart/persistence. The Playwright report is available as [artifact 18036034501](https://github.com/saveoo/perfum/actions/runs/52265867392/artifacts/18036034501).

The review E2E journey submits two review requests concurrently for the same synthetic customer/product and asserts exactly one `201 Created` and one `409 Conflict`, then verifies the accepted review is marked as a verified purchase and a later duplicate is rejected. This is CI evidence only; it does not replace staging verification.

Altare account configuration, protected legacy database migration, actual Telegram delivery, off-host backups, log forwarding, and rollback rehearsal remain unverified. No live or staging service was accessed or changed.
