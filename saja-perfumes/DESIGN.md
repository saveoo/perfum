---
version: 1.0
name: Saja Perfumes
description: نظام تصميم موحّد لمتجر سَجَى العربي — Modern Luxury Editorial
source:
  repository: https://github.com/saveoo/perfum/tree/main/saja-perfumes
  live_site: https://perfum.go.altare.global/
  inspected_at: 2026-12-26
  pages:
    - /
    - /shop.html
    - /product.html?id=white-petal
    - /checkout.html
    - /account.html
    - /track.html
    - /contact.html
    - /about.html
    - /privacy.html
    - /shipping.html
    - /terms.html
    - /admin.html
colors:
  ink: "#1c1a17"
  ink-muted: "#5f5a52"
  accent: "#8a6a3b"
  accent-hover: "#73572f"
  accent-soft: "#ebe4d8"
  background: "#f6f5f1"
  surface: "#ffffff"
  surface-subtle: "#efece6"
  line: "#e2ddd3"
  input-border: "#bfb8ac"
  dark-band: "#1b1916"
  dark-surface: "#25221e"
  dark-line: "#34302a"
  dark-ink: "#f4f1eb"
  dark-muted: "#b5aea3"
  dark-accent: "#cbb082"
  success: "#2f6b47"
  danger: "#9b3b2e"
typography:
  display:
    fontFamily: "Thmanyah Serif Display"
    fallback: "Georgia, serif"
  editorial:
    fontFamily: "Thmanyah Serif Text"
    fallback: "Georgia, serif"
  ui:
    fontFamily: "Thmanyah Sans"
    fallback: "system-ui, -apple-system, sans-serif"
  hero:
    fontFamily: "Thmanyah Serif Display"
    fontSize: "clamp(2.4rem, 5vw, 4.1rem)"
    fontWeight: 700
    lineHeight: 1.2
  h2:
    fontFamily: "Thmanyah Serif Display"
    fontSize: "clamp(1.8rem, 3vw, 2.5rem)"
    fontWeight: 700
    lineHeight: 1.25
  product-name:
    fontFamily: "Thmanyah Serif Display"
    fontSize: "1.5rem"
    fontWeight: 700
    lineHeight: 1.3
  lead:
    fontFamily: "Thmanyah Serif Text"
    fontSize: "1.12rem"
    lineHeight: 1.85
  body:
    fontFamily: "Thmanyah Sans"
    fontSize: "1rem"
    lineHeight: 1.65
  button:
    fontFamily: "Thmanyah Sans"
    fontSize: ".95rem"
    fontWeight: 500
rounded:
  sm: "4px"
  md: "10px"
  lg: "14px"
  full: "999px"
spacing:
  xs: "8px"
  sm: "12px"
  md: "20px"
  grid: "28px"
  xl: "56px"
  section: "80px"
  container: "1220px"
breakpoints:
  mobile: "640px"
  navigation: "780px"
  tablet: "960px"
motion:
  base:
    duration: "150-500ms"
    timingFunction: "cubic-bezier(0.22, 1, 0.36, 1)"
  hero-current:
    duration: "350ms"
    type: "opacity/transform entrance"
  reveal-current:
    duration: "700ms"
    translateY: "32px"
  press:
    duration: "150ms"
    type: "scale"
  drawer:
    duration: "350ms"
    timingFunction: "cubic-bezier(0.2, 0, 0, 1)"
components:
  button-primary:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.surface}"
    rounded: "{rounded.sm}"
    minHeight: "46px"
  button-primary-hover:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.surface}"
  button-secondary:
    backgroundColor: "{colors.surface-subtle}"
    textColor: "{colors.ink}"
    borderColor: "{colors.line}"
  size-pill-selected:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
  product-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
  product-family:
    textColor: "{colors.accent}"
  page-head:
    backgroundColor: "{colors.surface-subtle}"
    textColor: "{colors.ink-muted}"
  dark-card:
    backgroundColor: "{colors.dark-surface}"
    textColor: "{colors.dark-muted}"
    rounded: "{rounded.md}"
  toast:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.surface}"
    rounded: "{rounded.full}"
---

# نظام تصميم سَجَى

## 1. اتجاه العلامة

**Modern Luxury Editorial + Cinematic Fragrance Experience**

دار عطور نيش عربية معاصرة. ينبغي أن يبدو المتجر هادئًا، تحريريًا، دافئًا، ومترفًا دون زخرفة زائدة. احتفظ باللغة العربية وRTL وبالهوية الحالية؛ لا تستبدلها بقالب متجر عام.

## 2. مصادر الاستخراج وحدوده

- المرجع الحي: https://perfum.go.altare.global/
- ملفات التنفيذ المرجعية: `styles.css`، `index.html`، `shop.html`، `product.html`، والصفحات المستقلة.
- الخطوط محمّلة من: https://cdn.jsdelivr.net/npm/@dawod/thmanyah-font-web/index.css
- استُخدمت بنية HTML وCSS الفعلية، وبيانات Firecrawl للهوية، واختبارات تفاعلية محدودة للمتجر والحساب.
- أُنشئت لقطات Desktop وMobile للمتجر وصفحة المنتج والحساب؛ روابط اللقطات أعادها Firecrawl، لكن لم يتسنَّ فحص بكسلاتها مباشرة. لذلك القيم الرقمية أدناه مستخرجة من CSS/HTML وليست تقديرات بصرية.
- لا يثبت فحص صفحة واحدة سلوك جميع الأجهزة أو حالات تسجيل الدخول. لوحة الإدارة فُحصت من المصدر والواجهة العامة دون تسجيل دخول أو تغيير بيانات.

## 3. الألوان وأدوارها

| الدور | القيمة | الاستخدام |
|---|---|---|
| Ink | `#1C1A17` | النصوص الرئيسية والأزرار |
| Ink muted | `#5F5A52` | النصوص الثانوية |
| Accent | `#8A6A3B` | التمييز الذهبي الدافئ والروابط النشطة |
| Accent hover | `#73572F` | حالة التحويم |
| Accent soft | `#EBE4D8` | الخلفيات الهادئة واختيار الحجم |
| Background | `#F6F5F1` | خلفية المتجر |
| Surface | `#FFFFFF` | البطاقات والحقول |
| Surface subtle | `#EFECE6` | رؤوس الصفحات والأسطح الثانوية |
| Line | `#E2DDD3` | الحدود والفواصل |
| Dark band | `#1B1916` | الأقسام التحريرية الداكنة |
| Dark accent | `#CBB082` | التمييز فوق الأسطح الداكنة |
| Danger | `#9B3B2E` | الأخطاء ونفاد المخزون وحالة المفضلة النشطة عند الحاجة |
| Success | `#2F6B47` | حالات النجاح |

الأحمر ليس لون الهوية الأساسي؛ استخدامه الحالي في المتغيرات مرتبط بحالات الخطر وبعض حالات المفضلة. لا ترفعه إلى لون CTA أو لون رابط عام. الذهبي هو لون التمييز الأساسي.

## 4. الخطوط

- **Thmanyah Serif Display:** العناوين الرئيسية، عناوين الأقسام، أسماء العطور.
- **Thmanyah Serif Text:** الفقرات التحريرية والسردية.
- **Thmanyah Sans:** التنقل، النصوص، الحقول، الأزرار والبيانات.
- استخدم أرقامًا ثابتة العرض للأسعار والأعداد، وحافظ على ارتفاع سطر مريح للعربية.
- تجنب تحميل عائلات خطوط إضافية ما لم تكن هناك حاجة مثبتة.

## 5. التخطيط والاستجابة

- الحاوية الرئيسية: أقصى عرض 1220px، مع هوامش داخلية مرنة.
- شبكة المنتجات الحالية: 3 أعمدة على الشاشات الواسعة، عمودان حتى 960px، وعمود واحد حتى 640px.
- نقاط الاستجابة المعرفة: 960px، 780px، 640px.
- استخدم الخصائص المنطقية مثل `margin-inline` و`inset-inline` و`padding-block`، ولا تفترض اتجاه LTR.
- يجب ألا يتجاوز أي عنصر عرض الشاشة. كشف الفحص الحي في صفحة الحساب تجاوزًا إلى 488px عند viewport بعرض 390px؛ أُصلح تعارض قاعدة `max-width:640px` وأضيفت قائمة هاتف موحدة عبر `account-nav.js` لتشمل صفحات الحساب والتتبع وإتمام الطلب.
- جداول لوحة الإدارة يمكن أن تحتفظ بتمرير أفقي داخل حاوية الجدول، لا على مستوى الصفحة كلها.

## 6. المكونات

- **Header:** شعار سَجَى، روابط تنقل، حساب/دخول، سلة؛ شريط ثابت بخلفية عاجية شفافة وتمويه محدود.
- **Primary CTA:** خلفية داكنة ونص فاتح؛ الذهبي لحالة hover فقط.
- **Product card:** صورة المنتج، شارة اختيارية، العائلة، السعر، الاسم، النوتات، اختيار الحجم، إضافة للسلة، ومفضلة.
- **Product detail:** صورة/معرض، معلومات العطر، الهرم العطري، الحجم والكمية، CTA، التقييمات والمنتجات ذات الصلة.
- **Cart drawer:** ملخص المنتجات والكميات والمجموع والتقدم نحو الشحن المجاني.
- **Forms:** تسميات صريحة، رسائل خطأ ونجاح، وحالات تحميل وتعطيل.
- **Admin:** مؤشرات مختصرة، تبويبات، جداول قابلة للتمرير، ونماذج تحرير؛ واجهته عملية أولًا مع مشاركة الرموز اللونية والخطوط.

## 7. الصور والأصول الحالية

لا تستبدل الصور الأصلية بصور تجريبية. الأصول الموجودة:

- `images/hero-oud.jpg` — صورة الهيرو والعود الأسمَر (نحو 525KB).
- `images/perfume-rose.jpg` — بتلة الغسق (نحو 476KB).
- `images/perfume-citrus.jpg` — فجر كالابريا (نحو 563KB).
- `images/perfume-wood.jpg` — أرز الظلال وتين الحجر (نحو 501KB).

تُستخدم صور بعض المنتجات لأكثر من منتج؛ لا تفترض أنها صور عبوات مختلفة. احتفظ بالأصول ما دامت مطابقة للمنتج. فرصة تحسين مؤكدة للأداء: توفير WebP/AVIF أو ضغط محسوب، مع أبعاد صريحة ونسخ responsive عند الإمكان، دون تغيير مظهر العبوة أو قصّها بصورة تضر بها.

## 8. الحركة الحالية والتوجيه الإبداعي

الحركة الحالية تتضمن دخولًا أوليًا للعناصر، وظهور الأقسام عبر IntersectionObserver، وانتقالات قصيرة للبطاقات والأزرار والسلة، ودعم `prefers-reduced-motion`.

التطوير الإبداعي المنفذ في فرع `redesign/premium-creative-audit`:
1. **Hero reveal:** كشف زجاجة العطر عبر `clip-path` خلال نحو 1050ms، مع استقرار تدريجي للصورة.
2. **Glass light sweep:** مرور ضوء واحد ناعم على الزجاج خلال 1700ms؛ لا يوجد وميض أو تكرار مستمر.
3. **Scent trails:** ثلاثة مسارات SVG رفيعة ببطء شديد (26–42 ثانية للدورة) توحي بانتشار الرائحة، دون دخان أو صور بديلة.
4. **Product response:** رفع طفيف للبطاقة وتكبير الصورة عند hover على الأجهزة التي تدعم المؤشر، وحركة محدودة لصورة المنتج.
5. **Note layers:** دخول متتابع لطبقات المقدمة والقلب والقاعدة.
6. **Page transitions:** تفعيل View Transitions كتحسين تدريجي للمتصفحات الداعمة فقط.

قواعد التنفيذ:
- حرّك `transform` و`opacity` قدر الإمكان، وتجنب تحريك خصائص التخطيط.
- لا تستخدم parallax أو الحركة المستمرة إلا إذا أضافت معنى واضحًا.
- احترم `prefers-reduced-motion`، ولا تجعل أي معلومة تعتمد على الحركة وحدها.
- لا تضف مكتبة حركة ثقيلة قبل إثبات الحاجة.
- اختبر الهاتف والأجهزة الضعيفة، وتأكد من أن المحتوى يظهر حتى عند فشل JavaScript.

## 9. إمكانية الوصول

- RTL دلالي مع `lang="ar"` و`dir="rtl"`.
- حالات `:focus-visible` واضحة، وتسميات حقول مرتبطة بها.
- أزرار الأيقونات لها `aria-label` وحالة `aria-pressed` أو `aria-expanded` عند انطباقها.
- رسائل حالة النماذج تستخدم `role="status"` أو `aria-live` عند الحاجة.
- تباين كافٍ للنصوص الثانوية والذهبي على الخلفيات الفاتحة. لون النص الصغير فوقية الهيرو يستخدم البني الداكن `#5F4726`، ودخوله يحرك موضعه فقط دون خفض العتامة حتى لا ينخفض التباين عن WCAG AA أثناء الحركة.
- لا تعتمد على hover وحده، وراعِ أحجام اللمس على الهاتف.

## 10. قيود التنفيذ

- لا تغيّر بيانات المنتجات أو الأسعار أو المخزون أو العملاء والطلبات.
- لا تغيّر API أو قاعدة البيانات لمجرد إعادة التصميم.
- لا تحذف `app.js` أو تدمج الملفات المتشابهة قبل إثبات أنها غير مستخدمة وأنه لا توجد مراجع نشر لها.
- لا تعرض بيانات ديناميكية عبر HTML غير مهروب. أضيف `escapeHTML` مركزي وقيود على روابط صور المنتجات لتكون من مجلد `/images/` على النطاق نفسه، مع تطبيق الهروب على بطاقات المنتجات وصفحة المنتج والسلة والمشاهدة الأخيرة ونتيجة الاختبار.
- أضيف رمز favicon إلى الصفحات المستقلة التي كانت تستدعي `/favicon.ico` وتعيد 404.
- لم يُحذف `app.js` رغم تشابهه مع `storefront-v2.js`؛ لم يُثبت أنه آمن للحذف من دون فحص مراجع النشر.
- حافظ على عناوين الصفحات وcanonical وJSON-LD والروابط الحالية.
- أي اختلاف جديد في اللون أو الخط أو الحركة يجب توثيقه هنا بدل إضافته عشوائيًا.
