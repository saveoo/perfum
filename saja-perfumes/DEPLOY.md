# دليل تشغيل ونشر متجر سَجَى

> ملاحظة مهمة: **Surge** (`saja-perfumes.surge.sh`) يستضيف ملفات ثابتة فقط (`HTML/CSS/JS`) ولا يشغّل `server.py` أو `SQLite`. لتشغيل المتجر كاملاً بالباك إند استخدم استضافة تدعم Python (مثل **Render** أو **Railway** أو **VPS**).

## 1. التشغيل المحلي
```powershell
python server.py
```
* المتجر: `http://localhost:8000/index.html`
* إتمام الطلب: `http://localhost:8000/checkout.html`
* تتبّع الطلب: `http://localhost:8000/track.html`
* لوحة التحكم: `http://localhost:8000/admin.html` (يجب ضبط `SAJA_ADMIN_PASS` قبل التشغيل).
* كود خصم تجريبي جاهز: `SAJA10` (خصم 10%)

## 2. متغيرات البيئة قبل النشر
* `PORT` — منفذ التشغيل (افتراضياً `8000`)
* `SAJA_ADMIN_PASS` — كلمة مرور إدارة قوية وفريدة (16 حرفاً على الأقل). الخادم يرفض التشغيل إذا لم تُضبط.`
* `TELEGRAM_BOT_TOKEN` و `TELEGRAM_CHAT_ID` — (اختياري) لو أضفتهم سيصلك إشعار فوري على تيليجرام مع كل طلب جديد.

## 3. النسخ الاحتياطي
```powershell
python backup.py
```
ينشئ نسخة مضغوطة آمنة من `saja.db` ومجلد `images/` داخل `backups/`.
