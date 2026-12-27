# سَجَى — Rust migration

هذا المجلد هو مسار التحويل التدريجي إلى Rust داخل المستودع نفسه. يبدأ التنفيذ بخادم
Axum يتصل بقاعدة SQLite الحالية للقراءة، ويقدّم الملفات العامة الحالية كما هي. لا يزال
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
- [x] اختبارات API وكتالوج بقاعدة SQLite مؤقتة اصطناعية.
- [ ] تحويل بقية واجهات API ومجالات لوحة التحكم.
- [ ] نقل المصادقة والجلسات وTOTP والصلاحيات إلى Rust مع اختبارات توافق.
- [ ] ترحيلات SQLite متوافقة ومختبرة على نسخ اصطناعية.
- [ ] واجهة Leptos تدريجياً مع مطابقة نظام التصميم الحالي.
- [ ] اختبارات تكامل وواجهة ومتصفح قبل تحويل الإنتاج.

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

Rust now also serves the legacy admin order-alert, authentication-event, audit-log, review moderation, and store-settings endpoints. Review deletions and settings updates create audit records. Staff-account mutations and image upload remain explicitly pending; the existing admin UI must not treat those actions as migrated. The static HTML/CSS/JavaScript interface is still served as assets by Axum, so the frontend has not been rewritten in Leptos and does not require Python at runtime when the Rust server is used. This is a transitional state, not a production cutover approval.
