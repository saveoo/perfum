---
version: alpha
name: Saja Perfumes
description: متجر عطور عربي (RTL) بطابع تحريري هادئ
colors:
  primary: "#1c1a17"
  secondary: "#5f5a52"
  tertiary: "#8a6a3b"
  tertiary-hover: "#73572f"
  accent-soft: "#ebe4d8"
  neutral: "#f6f5f1"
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
  hero:
    fontFamily: Thmanyah Serif Display
    fontSize: 4.1rem
    fontWeight: 700
    lineHeight: 1.2
  h2:
    fontFamily: Thmanyah Serif Display
    fontSize: 2.5rem
    fontWeight: 700
    lineHeight: 1.25
  product-name:
    fontFamily: Thmanyah Serif Display
    fontSize: 1.5rem
    fontWeight: 700
    lineHeight: 1.3
  lead:
    fontFamily: Thmanyah Serif Text
    fontSize: 1.12rem
    lineHeight: 1.85
  body:
    fontFamily: Thmanyah Sans
    fontSize: 1rem
    lineHeight: 1.65
  button:
    fontFamily: Thmanyah Sans
    fontSize: 0.95rem
    fontWeight: 500
rounded:
  sm: 4px
  md: 10px
  lg: 14px
  full: 999px
spacing:
  xs: 8px
  sm: 12px
  md: 20px
  grid: 28px
  xl: 56px
  section: 80px
  container: 1220px
motion:
  base:
    duration: 500ms
    timingFunction: cubic-bezier(0.22, 1, 0.36, 1)
  reveal:
    duration: 700ms
    timingFunction: cubic-bezier(0.22, 1, 0.36, 1)
    translateY: 32px
  press:
    duration: 150ms
    timingFunction: ease-out
  drawer:
    duration: 350ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.surface}"
    typography: "{typography.button}"
    rounded: "{rounded.sm}"
    height: 46px
  button-primary-hover:
    backgroundColor: "{colors.tertiary}"
    textColor: "{colors.surface}"
  size-pill-selected:
    backgroundColor: "{colors.accent-soft}"
    textColor: "{colors.primary}"
    rounded: "{rounded.sm}"
  product-card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.primary}"
    rounded: "{rounded.md}"
  product-family:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.tertiary}"
  page-head:
    backgroundColor: "{colors.surface-subtle}"
    textColor: "{colors.secondary}"
  dark-card:
    backgroundColor: "{colors.dark-surface}"
    textColor: "{colors.dark-muted}"
    rounded: "{rounded.md}"
  toast:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.surface}"
    rounded: "{rounded.full}"
---

## Overview

دار عطور نيش معاصرة في القاهرة. الإحساس تحريري فاخر وهادئ: خلفية فاتحة، بنّي إسبريسو، ولمسة نحاس عتيق. الواجهة عربية من اليمين لليسار.

## Colors

- **primary** للنصوص والأزرار الأساسية.
- **tertiary** (النحاسي) للتمييز والتحويم فقط، باعتدال.
- **neutral** خلفية الصفحة، و**surface** للبطاقات.
- ألوان **dark-** للشريط الداكن، ومعاها **dark-accent** بدل النحاسي العادي.

## Typography

Serif Display للعناوين، وSerif Text للفقرات التعريفية، وSans للواجهة. الأسعار بأرقام `tabular-nums`.

## Layout

حاوية أقصاها 1220px. شبكة المنتجات 3 أعمدة، ثم 2 تحت 960px، ثم 1 تحت 640px. استخدم الخصائص المنطقية (`inline-start`) بدل يمين ويسار.

## Elevation & Depth

- البطاقة: `0 1px 2px rgba(28,26,23,.04), 0 8px 24px rgba(28,26,23,.05)`
- الطبقات العائمة: `0 24px 60px rgba(28,26,23,.18)`

## Shapes

زوايا صغيرة للأزرار والحقول، ومتوسطة للبطاقات والصور، ودائرية كاملة للشارات والفلاتر.

## Motion

الحركة الأساسية منحنى `cubic-bezier(0.22,1,0.36,1)` بمدة 500ms للتغيير في المواضع. الضغط يصغّر العنصر إلى 0.96، والأقسام تظهر بالتدرج عند الوصول إليها (ترتفع 32px وتظهر خلال 700ms) مرة واحدة فقط. الحركة تقتصر على `transform` و`opacity`. تحت `prefers-reduced-motion` تظهر العناصر من غير حركة.

## Voice & Content Strategy

عربية فصحى هادئة ومختصرة، بلا مبالغة تسويقية. الأسعار بالجنيه المصري (ج.م).

## Components

الأزرار، بطاقة المنتج، حبّات اختيار الحجم، سلة جانبية، وتنبيه عائم.

## Do's and Don'ts

- استخدم متغيرات CSS بدل كتابة الألوان مباشرة.
- لا تضف ألوان تمييز جديدة.
- لا تستخدم النحاسي العادي على الخلفيات الداكنة.
