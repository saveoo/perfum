"""Saja Perfumes — Production-Ready Lightweight Backend (Python stdlib + SQLite).

Run:
    python server.py
Environment variables:
    PORT=8000              Server port
    SAJA_ADMIN_PASS=...    Required strong admin password (16+ characters)
    TELEGRAM_BOT_TOKEN=... Optional Telegram bot token for instant order alerts
    TELEGRAM_CHAT_ID=...   Optional Telegram chat ID for instant order alerts
    SAJA_TRUSTED_PROXY_IPS=... Comma-separated trusted proxy IPs/CIDRs for client IP resolution
"""

from __future__ import annotations

import base64
import csv
import io
import hmac
import hashlib
import ipaddress
from html import escape as html_escape
import json
import mimetypes
import os
import re
import secrets
import sqlite3
import threading
import urllib.request
from datetime import datetime, timedelta, timezone
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlparse
from zoneinfo import ZoneInfo

BASE_DIR = Path(__file__).resolve().parent
DB_PATH = BASE_DIR / "saja.db"
HOST = os.environ.get("HOST", "0.0.0.0")
PORT = int(os.environ.get("PORT") or os.environ.get("SERVER_PORT") or "8000")
ADMIN_PASSWORD = os.environ.get("SAJA_ADMIN_PASS", "").strip()
ANALYTICS_ENABLED = os.environ.get("SAJA_ANALYTICS_ENABLED", "").strip().lower() in {"1", "true", "yes"}
TELEGRAM_BOT_TOKEN = os.environ.get("TELEGRAM_BOT_TOKEN", "").strip()
TELEGRAM_CHAT_ID = os.environ.get("TELEGRAM_CHAT_ID", "").strip()
TRUSTED_PROXY_IPS = tuple(ip.strip() for ip in os.environ.get("SAJA_TRUSTED_PROXY_IPS", "").split(",") if ip.strip())
AUTH_LOG_RETENTION_DAYS = 180
CAIRO_TZ = ZoneInfo("Africa/Cairo")
ADMIN_PAGE_SIZE_DEFAULT = 25
ADMIN_PAGE_SIZE_MAX = 100
FREE_SHIPPING_THRESHOLD = 800
SHIPPING_FEE = 60
ALLOWED_STATUSES = {"new", "confirmed", "shipped", "delivered", "cancelled"}
EG_PHONE_RE = re.compile(r"^01[0125]\d{8}$")
EMAIL_RE = re.compile(r"^[^\s@]+@[^\s@]+\.[^\s@]+$")
COUPON_RE = re.compile(r"^[A-Z0-9_-]{3,20}$")


def detect_image_extension(raw_bytes: bytes) -> str | None:
    """Return the actual image type using file signatures, not the client MIME label."""
    if raw_bytes.startswith(b"\xff\xd8\xff"):
        return "jpg"
    if raw_bytes.startswith(b"\x89PNG\r\n\x1a\n"):
        return "png"
    if len(raw_bytes) >= 12 and raw_bytes[:4] == b"RIFF" and raw_bytes[8:12] == b"WEBP":
        return "webp"
    return None


def render_product_seo(document: str, product: dict, product_id: str) -> str:
    """Render crawlable product metadata from the authoritative catalog record."""
    name = str(product.get("name") or "عطر سَجَى").strip()
    short_notes = str(product.get("shortNotes") or "").strip()
    description = str(product.get("description") or "").strip()
    meta_description = " ".join(part for part in (short_notes, description) if part)[:300]
    title = f"{name} — سَجَى"
    canonical = f"https://perfum.go.altare.global/product.html?id={product_id}"
    image_path = str(product.get("image") or "images/hero-oud.jpg").strip()
    parsed_image = urlparse(image_path)
    if parsed_image.scheme == "https" and parsed_image.netloc:
        image_url = image_path
    else:
        image_url = f"https://perfum.go.altare.global/{image_path.lstrip('/')}"
    prices = product.get("prices") or {}
    valid_prices = [int(prices.get(size, 0) or 0) for size in ("50", "100")]
    valid_prices = [price for price in valid_prices if price > 0]
    schema = {
        "@context": "https://schema.org",
        "@type": "Product",
        "name": name,
        "description": meta_description,
        "image": [image_url],
        "sku": product_id,
        "category": str(product.get("family") or ""),
        "brand": {"@type": "Brand", "name": "سَجَى"},
    }
    if valid_prices:
        schema["offers"] = {
            "@type": "AggregateOffer",
            "priceCurrency": "EGP",
            "lowPrice": min(valid_prices),
            "highPrice": max(valid_prices),
            "offerCount": len(valid_prices),
            "availability": "https://schema.org/InStock" if int(product.get("stock") or 0) > 0 else "https://schema.org/OutOfStock",
            "url": canonical,
        }

    document = re.sub(r"<title>.*?</title>", f"<title>{html_escape(title)}</title>", document, count=1, flags=re.I | re.S)

    def set_meta(pattern: str, value: str) -> None:
        nonlocal document
        escaped = html_escape(value, quote=True)
        document = re.sub(pattern, lambda match: match.group(1) + escaped + match.group(2), document, count=1, flags=re.I)

    set_meta(r'(<meta\s+name="description"\s+content=")[^"]*(")', meta_description)
    set_meta(r'(<link\s+rel="canonical"\s+href=")[^"]*(")', canonical)
    set_meta(r'(<meta\s+property="og:type"\s+content=")[^"]*(")', "product")
    set_meta(r'(<meta\s+property="og:title"\s+content=")[^"]*(")', title)
    set_meta(r'(<meta\s+property="og:description"\s+content=")[^"]*(")', meta_description)
    set_meta(r'(<meta\s+property="og:url"\s+content=")[^"]*(")', canonical)
    set_meta(r'(<meta\s+property="og:image"\s+content=")[^"]*(")', image_url)
    set_meta(r'(<meta\s+name="twitter:title"\s+content=")[^"]*(")', title)
    set_meta(r'(<meta\s+name="twitter:description"\s+content=")[^"]*(")', meta_description)
    set_meta(r'(<meta\s+name="twitter:image"\s+content=")[^"]*(")', image_url)

    schema_json = json.dumps(schema, ensure_ascii=False).replace("&", "\\u0026").replace("<", "\\u003c").replace(">", "\\u003e")
    script = f'<script id="product-jsonld" type="application/ld+json">{schema_json}</script>'
    if "</head>" in document and 'id="product-jsonld"' not in document:
        document = document.replace("</head>", script + "</head>", 1)
    return document

LOGIN_MAX_FAILS = 5
LOGIN_WINDOW_SEC = 300
USER_SESSION_COOKIE = "saja_customer_session"
USER_SESSION_DAYS = 30
PASSWORD_ITERATIONS = 240_000

DEFAULT_SETTINGS = {
    "brand_name": "سَجَى",
    "brand_sub": "دار عطور",
    "announcement": "",
    "hero_note": "إصدار موسم 2026",
    "hero_title": "عطورٌ تُروى بهدوء وتبقى طويلاً",
    "hero_desc": "تركيبات نيش مُعتّقة بتركيز Parfum 28%، تمزج بين دفء العود المدخّن، صفاء الحمضيات، وأناقة الزهور البيضاء في زجاج ثقيل مصمم ليبقى.",
    "hero_image": "images/hero-oud.jpg",
    "free_shipping_threshold": str(FREE_SHIPPING_THRESHOLD),
    "shipping_fee": str(SHIPPING_FEE),
    "whatsapp": "",
    "email": "",
    "footer_tagline": "دار عطور نيش معاصرة — القاهرة، مصر.",
}

SEED_PRODUCTS = [
    (
        "saja-oud", "العود الأسمَر", "oud", "عود وشرقي", "الأكثر مبيعاً",
        "images/hero-oud.jpg", "عود كمبودي، زعفران، عنبر مدخّن",
        "تركيبة مسائية دافئة تستهلها حدة الزعفران الأحمر، ثم تستقر على قلب من الورد التركي وقاعدة طويلة من العود الكمبودي والعنبر المدخّن.",
        "صُمّم هذا العطر ليكون التوقيع الرئيسي لدار سَجَى. يُعتّق المزيج داخل أوانٍ زجاجية معتمة لمدة ثمانية أسابيع حتى تهدأ حدّة التوابل وتندمج مع راتنج العود بسلاسة.",
        "زعفران أحمر، هيل أخضر، برغموت",
        "ورد تركي، بخور عُماني، جلد ناعم",
        "عود كمبودي، عنبر مدخّن، خشب الصندل",
        95, 88, 780, 1290, 25, 1,
    ),
    (
        "white-petal", "بتلة الغسق", "floral", "زهري", "جديد",
        "images/perfume-rose.jpg", "ياسمين سامباك، ورد دمشقي، مسك أبيض",
        "عطر زهري هادئ يبتعد عن الحلاوة الزائدة، يوازن بين نضارة الكمثرى الخضراء ورقّة الياسمين فوق قاعدة نظيفة من المسك الأبيض.",
        "مستوحى من هدوء الحدائق قبيل الغروب، حيث تلتقي برودة الندى بعطر الزهور البيضاء دون مبالغة.",
        "كمثرى خضراء، زهر البرتقال، فلفل وردي",
        "ياسمين سامباك، ورد دمشقي، سوسن",
        "مسك أبيض، خشب الكشمير، أمبروكسان",
        82, 70, 690, 1120, 30, 1,
    ),
    (
        "bergamot-dawn", "فجر كالابريا", "citrus", "حمضي ومنعش", "",
        "images/perfume-citrus.jpg", "برغموت إيطالي، شاي أخضر، نجيل الهند",
        "نفحة صباحية صافية تفتح الحواس بقشر البرغموت الطازج واليوسفي، تلتقي بأوراق الشاي الأخضر وخشب الأرز الخفيف.",
        "بُني على زيت البرغموت المعصور على البارد من جنوب إيطاليا ليعطي انطلاقة نظيفة ومشرقة تلائم الصباح والأجواء الدافئة.",
        "برغموت كالابريا، ليمون صقلي، يوسفي",
        "شاي أخضر، نيرولي، ريحان حلو",
        "نجيل الهند، أرز أطلسي، مسك خفيف",
        74, 64, 620, 980, 28, 1,
    ),
    (
        "smoked-cedar", "أرز الظلال", "woody", "خشبي", "محدود",
        "images/perfume-wood.jpg", "خشب الأرز، إليمي، تبغ فاتح",
        "خشبي جاف ومتزن يستحضر هدوء المكتبات القديمة، حيث تتداخل نغمات الأرز المدخّن مع راتنج الإليمي ولمسة تبغ دافئة.",
        "إصدار موسمي بكميات صغيرة يركّز على الأخشاب الجافة والراتنجات الصافية بعيداً عن الفانيليا الثقيلة.",
        "فلفل أسود، عرعر، جريب فروت",
        "راتنج الإليمي، خشب الغاياك، تبغ فاتح",
        "أرز فرجينيا، باتشولي، طحلب البلوط",
        90, 78, 740, 1190, 18, 0,
    ),
    (
        "amber-silk", "حرير العنبر", "oud", "عود وشرقي", "",
        "images/hero-oud.jpg", "عنبر ذهبي، فانيليا جافة، بنزوين",
        "لمسة شرقية ناعمة تمنح دفئاً يومياً دون ثقل، ترتكز على راتنج البنزوين والفانيليا غير المحلّاة مع قليل من القرفة.",
        "تفسير هادئ ومعاصر للعنبر الشرقي التقليدي، صُمّم للارتداء اليومي طوال فصول الخريف والشتاء.",
        "قرفة سيلانية، برتقال دموي",
        "لابدانوم، بنزوين سيامي، تونكا",
        "عنبر ذهبي، فانيليا جافة، خشب الصندل",
        88, 80, 720, 1160, 22, 0,
    ),
    (
        "fig-stone", "تين الحجر", "woody", "خشبي", "",
        "images/perfume-wood.jpg", "ورق التين، حليب جوز الهند، صندل",
        "عطر أخضر خشبي مستوحى من حدائق البحر المتوسط في الظهيرة، يمزج مرارة ورق التين بدفء خشب الصندل الناعم.",
        "يجمع بين خضرة الأوراق الحجرية ولمسة خشبية كريمية ناعمة تترك أثراً لطيفاً على الملابس والبشرة.",
        "ورق التين الأخضر، برغموت",
        "ثمرة التين، لمسة حليب ناعمة، شاي أسود",
        "خشب الصندل، أرز أبيض، مسك",
        80, 68, 660, 1050, 20, 0,
    ),
]


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat(timespec="seconds")


def cairo_date_bounds(date_from: str, date_to: str) -> tuple[str, str]:
    """Convert inclusive Cairo calendar dates to a UTC half-open interval."""
    try:
        first = datetime.fromisoformat(date_from).date()
        last = datetime.fromisoformat(date_to).date()
    except (TypeError, ValueError) as exc:
        raise ValueError("استخدم التاريخ بصيغة سنة-شهر-يوم.") from exc
    if first > last or (last - first).days > 3660:
        raise ValueError("نطاق التاريخ غير صالح أو أطول من المسموح.")
    start = datetime.combine(first, datetime.min.time(), tzinfo=CAIRO_TZ).astimezone(timezone.utc)
    end = datetime.combine(last + timedelta(days=1), datetime.min.time(), tzinfo=CAIRO_TZ).astimezone(timezone.utc)
    return start.isoformat(timespec="seconds"), end.isoformat(timespec="seconds")
def aggregate_expired_analytics(conn: sqlite3.Connection) -> None:
    today = datetime.now(CAIRO_TZ).date()
    today_text = today.isoformat()
    meta = conn.execute("SELECT last_cleanup_date FROM analytics_meta WHERE id = 1").fetchone()
    if meta and meta["last_cleanup_date"] == today_text: return
    cutoff_date = today - timedelta(days=90)
    cutoff_utc = datetime.combine(cutoff_date, datetime.min.time(), tzinfo=CAIRO_TZ).astimezone(timezone.utc).isoformat(timespec="seconds")
    old = conn.execute("SELECT visitor_hash, event_type, created_at FROM analytics_events WHERE created_at < ?", (cutoff_utc,)).fetchall()
    buckets = {}
    for event in old:
        day = datetime.fromisoformat(event["created_at"]).astimezone(CAIRO_TZ).date().isoformat()
        bucket = buckets.setdefault(day, {"views": 0, "visitors": set()})
        if event["event_type"] == "pageview": bucket["views"] += 1; bucket["visitors"].add(event["visitor_hash"])
    for day, bucket in buckets.items():
        conn.execute("INSERT INTO analytics_daily (cairo_date, page_views, browsers) VALUES (?, ?, ?) ON CONFLICT(cairo_date) DO UPDATE SET page_views = page_views + excluded.page_views, browsers = browsers + excluded.browsers", (day, bucket["views"], len(bucket["visitors"])))
    if old: conn.execute("DELETE FROM analytics_events WHERE created_at < ?", (cutoff_utc,))
    conn.execute("UPDATE analytics_meta SET last_cleanup_date = ? WHERE id = 1", (today_text,))
def coupon_is_usable(coupon: sqlite3.Row | dict | None, used_count: int, today: str | None = None) -> bool:
    if not coupon or not bool(coupon["active"]):
        return False
    expiry = str(coupon["expires_at"] or "").strip()
    if expiry and expiry[:10] < (today or datetime.now(CAIRO_TZ).date().isoformat()):
        return False
    limit = int(coupon["usage_limit"] or 0)
    return not limit or used_count < limit



def hash_customer_password(password: str) -> str:
    salt = secrets.token_bytes(16)
    digest = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, PASSWORD_ITERATIONS)
    return "pbkdf2_sha256$%s$%s$%s" % (
        PASSWORD_ITERATIONS,
        base64.urlsafe_b64encode(salt).decode("ascii"),
        base64.urlsafe_b64encode(digest).decode("ascii"),
    )


def verify_customer_password(password: str, stored: str) -> bool:
    try:
        algorithm, iterations, salt_text, digest_text = stored.split("$", 3)
        if algorithm != "pbkdf2_sha256":
            return False
        salt = base64.urlsafe_b64decode(salt_text.encode("ascii"))
        expected = base64.urlsafe_b64decode(digest_text.encode("ascii"))
        actual = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, int(iterations))
        return hmac.compare_digest(actual, expected)
    except (ValueError, TypeError):
        return False


ADMIN_ROLES = {
    "owner": {"*"},
    "manager": {"dashboard.read", "orders.read", "orders.write", "customers.read", "reports.read", "catalog.read", "catalog.write", "coupons.write", "support.read", "support.write", "settings.write", "security.read"},
    "orders": {"dashboard.read", "orders.read", "orders.write", "customers.read"},
    "catalog": {"dashboard.read", "catalog.read", "catalog.write"},
    "support": {"dashboard.read", "support.read", "support.write"},
    "analyst": {"dashboard.read", "orders.read", "customers.read", "reports.read"},
}
ADMIN_ROLE_LABELS = {"owner": "مالك المتجر", "manager": "مدير", "orders": "الطلبات", "catalog": "المنتجات", "support": "خدمة العملاء", "analyst": "التقارير"}

def admin_password_hash(password: str) -> str:
    salt = secrets.token_bytes(16)
    digest = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, PASSWORD_ITERATIONS)
    return "pbkdf2_sha256$%s$%s$%s" % (PASSWORD_ITERATIONS, base64.urlsafe_b64encode(salt).decode("ascii"), base64.urlsafe_b64encode(digest).decode("ascii"))

def generate_totp_secret() -> str:
    return base64.b32encode(secrets.token_bytes(20)).decode("ascii").rstrip("=")

def verify_totp(secret: str, code: str, now: int | None = None) -> bool:
    code = re.sub(r"\s+", "", str(code or ""))
    if not re.fullmatch(r"\d{6}", code):
        return False
    try:
        key = base64.b32decode(secret.upper() + "=" * ((8 - len(secret) % 8) % 8))
    except (ValueError, TypeError):
        return False
    counter = int((now if now is not None else datetime.now(timezone.utc).timestamp()) // 30)
    for offset in (-1, 0, 1):
        digest = hmac.new(key, (counter + offset).to_bytes(8, "big"), hashlib.sha1).digest()
        index = digest[-1] & 0x0F
        value = (int.from_bytes(digest[index:index + 4], "big") & 0x7FFFFFFF) % 1000000
        if hmac.compare_digest(f"{value:06d}", code):
            return True
    return False

def admin_permission_for_request(path: str, method: str) -> str | None:
    path = urlparse(path).path
    if path.startswith(("/api/admin/staff", "/api/admin/audit-log", "/api/admin/2fa")):
        return "owner.only"
    if path.startswith(("/api/admin/orders", "/api/admin/customers")):
        return "orders.write" if method in {"POST", "PATCH", "DELETE"} else "orders.read"
    if path.startswith(("/api/admin/reports", "/api/admin/analytics")): return "reports.read"
    if path == "/api/admin/summary": return "dashboard.read"
    if path.startswith(("/api/admin/products", "/api/admin/upload")):
        return "catalog.write" if method in {"POST", "PATCH", "DELETE"} else "catalog.read"
    if path.startswith("/api/admin/coupons"): return "coupons.write"
    if path.startswith(("/api/admin/messages", "/api/admin/newsletter", "/api/admin/reviews")):
        return "support.write" if method in {"POST", "PATCH", "DELETE"} else "support.read"
    if path.startswith("/api/admin/auth-events"): return "security.read"
    if path.startswith("/api/admin/settings"): return "settings.write"
    return None

def admin_role_allows(role: str, permission: str | None) -> bool:
    return True if role == "owner" or permission is None else permission in ADMIN_ROLES.get(role, set())

def admin_totp_uri(secret: str, username: str) -> str:
    return f"otpauth://totp/Saja%20Perfumes:{username}?secret={secret}&issuer=Saja%20Perfumes&algorithm=SHA1&digits=6&period=30"
def get_conn() -> sqlite3.Connection:
    conn = sqlite3.connect(DB_PATH)
    conn.row_factory = sqlite3.Row
    return conn


def _ensure_column(conn: sqlite3.Connection, table: str, column: str, definition: str) -> None:
    cols = {r["name"] for r in conn.execute(f"PRAGMA table_info({table})").fetchall()}
    if column not in cols:
        conn.execute(f"ALTER TABLE {table} ADD COLUMN {column} {definition}")


def init_db() -> None:
    with get_conn() as conn:
        conn.executescript(
            """
            CREATE TABLE IF NOT EXISTS products (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                family TEXT NOT NULL,
                badge TEXT NOT NULL DEFAULT '',
                image TEXT NOT NULL,
                short_notes TEXT NOT NULL DEFAULT '',
                description TEXT NOT NULL DEFAULT '',
                story TEXT NOT NULL DEFAULT '',
                top_notes TEXT NOT NULL DEFAULT '',
                heart_notes TEXT NOT NULL DEFAULT '',
                base_notes TEXT NOT NULL DEFAULT '',
                longevity INTEGER NOT NULL DEFAULT 80,
                sillage INTEGER NOT NULL DEFAULT 70,
                price_50 INTEGER NOT NULL,
                price_100 INTEGER NOT NULL,
                stock INTEGER NOT NULL DEFAULT 20,
                featured INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS users (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                email TEXT NOT NULL UNIQUE COLLATE NOCASE,
                password_hash TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS customer_sessions (
                token_hash TEXT PRIMARY KEY,
                user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS auth_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
                event_type TEXT NOT NULL,
                ip_address TEXT NOT NULL DEFAULT 'unknown',
                user_agent TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS orders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                customer_name TEXT NOT NULL,
                phone TEXT NOT NULL,
                governorate TEXT NOT NULL,
                address TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                items_json TEXT NOT NULL,
                subtotal INTEGER NOT NULL,
                discount_code TEXT NOT NULL DEFAULT '',
                discount_amount INTEGER NOT NULL DEFAULT 0,
                shipping_fee INTEGER NOT NULL,
                total INTEGER NOT NULL,
                status TEXT NOT NULL DEFAULT 'new',
                created_at TEXT NOT NULL,
                user_id INTEGER REFERENCES users(id)
            );

            CREATE TABLE IF NOT EXISTS coupons (
                code TEXT PRIMARY KEY,
                percent INTEGER NOT NULL,
                active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL DEFAULT '',
                usage_limit INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS reviews (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                product_id TEXT NOT NULL,
                author TEXT NOT NULL,
                rating INTEGER NOT NULL,
                comment TEXT NOT NULL,
                created_at TEXT NOT NULL,
                user_id INTEGER REFERENCES users(id),
                order_id INTEGER REFERENCES orders(id)
            );

            CREATE TABLE IF NOT EXISTS messages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                phone TEXT NOT NULL DEFAULT '',
                email TEXT NOT NULL DEFAULT '',
                message TEXT NOT NULL,
                created_at TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'new',
                replied_at TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS newsletter (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                email TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS admin_sessions (
                token TEXT PRIMARY KEY,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL DEFAULT ''
            );

            CREATE TABLE IF NOT EXISTS admin_users (
                id INTEGER PRIMARY KEY AUTOINCREMENT, username TEXT NOT NULL UNIQUE COLLATE NOCASE,
                display_name TEXT NOT NULL, password_hash TEXT NOT NULL, role TEXT NOT NULL,
                totp_secret TEXT NOT NULL, totp_enabled INTEGER NOT NULL DEFAULT 0,
                active INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS admin_audit_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT, actor_user_id INTEGER, actor_name TEXT NOT NULL,
                actor_role TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS analytics_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT, visitor_hash TEXT NOT NULL, path TEXT NOT NULL,
                event_type TEXT NOT NULL, created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_analytics_events_created ON analytics_events(created_at)
            ;
            CREATE INDEX IF NOT EXISTS idx_analytics_events_visitor ON analytics_events(visitor_hash, created_at)
            ;
            CREATE TABLE IF NOT EXISTS analytics_daily (
                cairo_date TEXT PRIMARY KEY, page_views INTEGER NOT NULL DEFAULT 0, browsers INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS analytics_meta (
                id INTEGER PRIMARY KEY CHECK (id = 1), start_date TEXT NOT NULL, last_cleanup_date TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS admin_totp_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1), secret TEXT NOT NULL DEFAULT '',
                enabled INTEGER NOT NULL DEFAULT 0, updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_orders_created_at ON orders(created_at);
            CREATE INDEX IF NOT EXISTS idx_products_stock ON products(stock);
            CREATE INDEX IF NOT EXISTS idx_customer_sessions_expiry ON customer_sessions(expires_at);
            CREATE INDEX IF NOT EXISTS idx_auth_events_ip_time ON auth_events(ip_address, event_type, created_at);
            CREATE INDEX IF NOT EXISTS idx_auth_events_user_time ON auth_events(user_id, created_at);
            CREATE TABLE IF NOT EXISTS order_status_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
                old_status TEXT NOT NULL DEFAULT '',
                new_status TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS order_internal_notes (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
                note TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_order_status_history_order ON order_status_history(order_id, id DESC);
            CREATE INDEX IF NOT EXISTS idx_order_internal_notes_order ON order_internal_notes(order_id, id DESC);
            CREATE INDEX IF NOT EXISTS idx_orders_phone ON orders(phone);
            CREATE INDEX IF NOT EXISTS idx_orders_status_date ON orders(status, created_at);
            """
        )
        # Safe migrations for pre-existing saja.db
        _ensure_column(conn, "orders", "discount_code", "TEXT NOT NULL DEFAULT ''")
        _ensure_column(conn, "orders", "discount_amount", "INTEGER NOT NULL DEFAULT 0")
        _ensure_column(conn, "orders", "user_id", "INTEGER REFERENCES users(id)")
        _ensure_column(conn, "orders", "gift_message", "TEXT NOT NULL DEFAULT ''")
        _ensure_column(conn, "orders", "is_gift", "INTEGER NOT NULL DEFAULT 0")
        _ensure_column(conn, "products", "archived", "INTEGER NOT NULL DEFAULT 0")
        _ensure_column(conn, "coupons", "expires_at", "TEXT NOT NULL DEFAULT ''")
        _ensure_column(conn, "coupons", "usage_limit", "INTEGER NOT NULL DEFAULT 0")
        _ensure_column(conn, "messages", "status", "TEXT NOT NULL DEFAULT 'new'")
        _ensure_column(conn, "messages", "replied_at", "TEXT NOT NULL DEFAULT ''")
        conn.execute("CREATE INDEX IF NOT EXISTS idx_messages_status ON messages(status, id DESC)")
        # Preserve legacy order notes while extracting the gift-card text into its own field.
        legacy_gifts = conn.execute("SELECT id, notes FROM orders WHERE gift_message = '' AND notes LIKE '%[تغليف هدية]%'").fetchall()
        for legacy in legacy_gifts:
            old_notes = str(legacy["notes"] or "")
            marker = "[تغليف هدية] "
            start = old_notes.find(marker)
            if start < 0:
                continue
            prefix = old_notes[:start].strip(" |")
            gift = old_notes[start + len(marker):].strip()
            if gift == "بدون رسالة مكتوبة":
                gift = ""
            conn.execute("UPDATE orders SET notes = ?, gift_message = ?, is_gift = 1 WHERE id = ?", (prefix, gift, legacy["id"]))
        conn.execute("INSERT INTO order_status_history (order_id, old_status, new_status, note, created_at) SELECT o.id, '', o.status, 'الحالة المسجلة قبل تفعيل سجل الحالات', o.created_at FROM orders o WHERE NOT EXISTS (SELECT 1 FROM order_status_history h WHERE h.order_id = o.id)")
        _ensure_column(conn, "reviews", "user_id", "INTEGER REFERENCES users(id)")
        _ensure_column(conn, "reviews", "order_id", "INTEGER REFERENCES orders(id)")
        conn.execute("CREATE UNIQUE INDEX IF NOT EXISTS idx_reviews_user_product ON reviews(user_id, product_id) WHERE user_id IS NOT NULL")
        conn.execute("DELETE FROM customer_sessions WHERE expires_at <= ?", (utc_now(),))
        auth_cutoff = (datetime.now(timezone.utc) - timedelta(days=AUTH_LOG_RETENTION_DAYS)).isoformat(timespec="seconds")
        conn.execute("DELETE FROM auth_events WHERE created_at < ?", (auth_cutoff,))
        _ensure_column(conn, "analytics_meta", "last_cleanup_date", "TEXT NOT NULL DEFAULT ''")
        _ensure_column(conn, "admin_sessions", "actor_user_id", "INTEGER")
        _ensure_column(conn, "admin_sessions", "actor_name", "TEXT NOT NULL DEFAULT 'مالك المتجر'")
        _ensure_column(conn, "admin_sessions", "actor_role", "TEXT NOT NULL DEFAULT 'owner'")
        conn.execute("CREATE INDEX IF NOT EXISTS idx_admin_audit_created ON admin_audit_log(created_at DESC)")
        conn.execute("CREATE INDEX IF NOT EXISTS idx_admin_sessions_actor ON admin_sessions(actor_user_id)")
        _ensure_column(conn, "admin_sessions", "expires_at", "TEXT NOT NULL DEFAULT ''")
        conn.execute("DELETE FROM admin_sessions WHERE expires_at = '' OR expires_at <= ?", (utc_now(),))
        for k, v in DEFAULT_SETTINGS.items():
            conn.execute("INSERT OR IGNORE INTO settings (key, value) VALUES (?, ?)", (k, v))

        now = utc_now()
        if conn.execute("SELECT COUNT(*) FROM products").fetchone()[0] == 0:
            conn.executemany(
                """
                INSERT INTO products (
                    id, name, category, family, badge, image, short_notes,
                    description, story, top_notes, heart_notes, base_notes,
                    longevity, sillage, price_50, price_100, stock, featured, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                [(*row, now) for row in SEED_PRODUCTS],
            )
        if conn.execute("SELECT COUNT(*) FROM coupons").fetchone()[0] == 0:
            conn.execute(
                "INSERT INTO coupons (code, percent, active, created_at, expires_at, usage_limit) VALUES (?, ?, 1, ?, '', 0)",
                ("SAJA10", 10, now),
            )

def get_settings(conn: sqlite3.Connection) -> dict[str, str]:
    merged = dict(DEFAULT_SETTINGS)
    for r in conn.execute("SELECT key, value FROM settings").fetchall():
        if r["key"] in DEFAULT_SETTINGS:
            merged[r["key"]] = r["value"]
    return merged


def row_to_product(row: sqlite3.Row) -> dict:
    return {
        "id": row["id"],
        "name": row["name"],
        "category": row["category"],
        "family": row["family"],
        "badge": row["badge"],
        "image": row["image"],
        "shortNotes": row["short_notes"],
        "description": row["description"],
        "story": row["story"],
        "pyramid": {
            "top": row["top_notes"],
            "heart": row["heart_notes"],
            "base": row["base_notes"],
        },
        "longevity": row["longevity"],
        "sillage": row["sillage"],
        "prices": {"50": row["price_50"], "100": row["price_100"]},
        "stock": row["stock"],
        "featured": bool(row["featured"]),
    }


def normalize_digits(text: str) -> str:
    trans = {}
    for i in range(10):
        trans[ord("\u0660") + i] = str(i)
        trans[ord("\u06F0") + i] = str(i)
    return text.translate(trans)


def normalize_phone(text: str) -> str:
    return normalize_digits(text).replace(" ", "").replace("-", "")


def notify_telegram(order_id: int, name: str, phone: str, gov: str, total: int, items: list[dict]) -> None:
    if not TELEGRAM_BOT_TOKEN or not TELEGRAM_CHAT_ID:
        return

    def _send() -> None:
        lines = [
            f"طلب جديد #{order_id} — دار سَجَى",
            f"العميل: {name} ({phone})",
            f"المحافظة: {gov}",
            f"الإجمالي: {total} ج.م",
            "المنتجات:",
            *[f"- {i['name']} ({i['size']} مل × {i['qty']})" for i in items],
        ]
        payload = json.dumps({"chat_id": TELEGRAM_CHAT_ID, "text": "\n".join(lines)}).encode("utf-8")
        req = urllib.request.Request(
            f"https://api.telegram.org/bot{TELEGRAM_BOT_TOKEN}/sendMessage",
            data=payload,
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=8):
                pass
        except Exception as exc:
            print(f"[telegram] notify failed: {exc}")

    threading.Thread(target=_send, daemon=True).start()



LOW_STOCK_THRESHOLD = 5


def build_dashboard_summary(conn: sqlite3.Connection, now: datetime | None = None) -> dict:
    """Build consistent, UTC-based store metrics for the admin overview."""
    current = now or datetime.now(timezone.utc)
    if current.tzinfo is None:
        current = current.replace(tzinfo=timezone.utc)
    today = current.astimezone(timezone.utc).date()
    chart_start = today - timedelta(days=13)
    product_start = today - timedelta(days=29)

    def day_start(day) -> str:
        return datetime.combine(day, datetime.min.time(), tzinfo=timezone.utc).isoformat(timespec="seconds")

    days = [(chart_start + timedelta(days=i)).isoformat() for i in range(14)]
    daily = {day: {"date": day, "revenue": 0, "orders": 0} for day in days}
    totals = conn.execute(
        """
        SELECT COUNT(*) AS orders_count,
               COALESCE(SUM(CASE WHEN status != 'cancelled' THEN total ELSE 0 END), 0) AS revenue,
               SUM(CASE WHEN status != 'cancelled' THEN 1 ELSE 0 END) AS active_orders,
               SUM(CASE WHEN status IN ('new', 'confirmed') THEN 1 ELSE 0 END) AS pending_orders
        FROM orders
        """
    ).fetchone()

    product_totals: dict[str, dict] = {}
    rows = conn.execute(
        "SELECT created_at, total, status, items_json FROM orders WHERE created_at >= ? ORDER BY created_at ASC",
        (day_start(product_start),),
    ).fetchall()
    for row in rows:
        if row["status"] == "cancelled":
            continue
        created_day = str(row["created_at"] or "")[:10]
        if created_day in daily:
            daily[created_day]["revenue"] += int(row["total"] or 0)
            daily[created_day]["orders"] += 1
        try:
            items = json.loads(row["items_json"] or "[]")
        except (TypeError, json.JSONDecodeError):
            items = []
        if not isinstance(items, list):
            continue
        for item in items:
            if not isinstance(item, dict):
                continue
            product_id = str(item.get("id", "")).strip()
            if not product_id:
                continue
            try:
                quantity = int(item.get("qty", 0))
                line_revenue = int(item.get("lineTotal", int(item.get("unitPrice", 0)) * quantity))
            except (TypeError, ValueError):
                continue
            if quantity <= 0 or line_revenue < 0:
                continue
            entry = product_totals.setdefault(
                product_id,
                {"id": product_id, "name": str(item.get("name") or product_id), "quantity": 0, "revenue": 0},
            )
            entry["quantity"] += quantity
            entry["revenue"] += line_revenue

    previous_days = [daily[day] for day in days[:7]]
    current_days = [daily[day] for day in days[7:]]
    previous_revenue = sum(day["revenue"] for day in previous_days)
    weekly_revenue = sum(day["revenue"] for day in current_days)
    weekly_orders = sum(day["orders"] for day in current_days)
    revenue_delta = round((weekly_revenue - previous_revenue) * 100 / previous_revenue, 1) if previous_revenue >= 5 else None

    products_count = conn.execute("SELECT COUNT(*) FROM products").fetchone()[0]
    low_stock_count = conn.execute(
        "SELECT COUNT(*) FROM products WHERE stock <= ?",
        (LOW_STOCK_THRESHOLD,),
    ).fetchone()[0]
    low_stock_rows = conn.execute(
        "SELECT id, name, stock FROM products WHERE stock <= ? ORDER BY stock ASC, name ASC LIMIT 8",
        (LOW_STOCK_THRESHOLD,),
    ).fetchall()
    messages_count = conn.execute("SELECT COUNT(*) FROM messages").fetchone()[0]
    newsletter_count = conn.execute("SELECT COUNT(*) FROM newsletter").fetchone()[0]
    recent_rows = conn.execute(
        "SELECT id, customer_name, total, status, created_at FROM orders WHERE status IN ('new', 'confirmed') ORDER BY id DESC LIMIT 6"
    ).fetchall()

    active_orders = int(totals["active_orders"] or 0)
    lifetime_revenue = int(totals["revenue"] or 0)
    return {
        "ordersCount": int(totals["orders_count"] or 0),
        "activeOrdersCount": active_orders,
        "revenue": lifetime_revenue,
        "averageOrderValue": round(lifetime_revenue / active_orders) if active_orders else 0,
        "productsCount": int(products_count),
        "newsletterCount": int(newsletter_count),
        "messagesCount": int(messages_count),
        "pendingOrdersCount": int(totals["pending_orders"] or 0),
        "lowStockCount": int(low_stock_count),
        "lowStockThreshold": LOW_STOCK_THRESHOLD,
        "weeklyRevenue": weekly_revenue,
        "previousWeekRevenue": previous_revenue,
        "revenueChangePercent": revenue_delta,
        "weeklyOrders": weekly_orders,
        "weeklyAverageOrderValue": round(weekly_revenue / weekly_orders) if weekly_orders else 0,
        "dailySales": current_days,
        "previousDailySales": previous_days,
        "topProducts": sorted(product_totals.values(), key=lambda p: (p["quantity"], p["revenue"]), reverse=True)[:5],
        "lowStockProducts": [
            {"id": row["id"], "name": row["name"], "stock": int(row["stock"])}
            for row in low_stock_rows
        ],
        "recentOrders": [
            {"id": row["id"], "name": row["customer_name"], "total": int(row["total"] or 0),
             "status": row["status"], "createdAt": row["created_at"]}
            for row in recent_rows
        ],
        "asOf": current.astimezone(timezone.utc).isoformat(timespec="seconds"),
    }


class SajaHandler(BaseHTTPRequestHandler):
    def log_message(self, format: str, *args) -> None:
        print(f"[{self.log_date_time_string()}] {format % args}")

    def send_csv(self, rows: list[list], filename: str) -> None:
        buffer = io.StringIO(newline="")
        writer = csv.writer(buffer)
        def safe_cell(value):
            if isinstance(value, str) and value[:1] in {"=", "+", "-", "@", "\t", "\r"}:
                return "'" + value
            return value
        writer.writerows([[safe_cell(value) for value in row] for row in rows])
        body = ("\ufeff" + buffer.getvalue()).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "text/csv; charset=utf-8")
        self.send_header("Content-Disposition", f'attachment; filename="{filename}"')
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def send_json(self, payload: dict | list, status: int = 200, extra_headers: dict | None = None) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("X-Frame-Options", "DENY")
        self.send_header("Referrer-Policy", "strict-origin-when-cross-origin")
        self.send_header("Permissions-Policy", "camera=(), microphone=(), geolocation=()")
        for header, value in (extra_headers or {}).items():
            self.send_header(header, value)
        self.end_headers()
        self.wfile.write(body)

    def read_json(self, max_bytes: int = 1_000_000) -> dict:
        length = int(self.headers.get("Content-Length", "0"))
        if length <= 0 or length > max_bytes:
            raise ValueError("حجم الطلب غير صالح.")
        raw = self.rfile.read(length)
        data = json.loads(raw.decode("utf-8"))
        if not isinstance(data, dict):
            raise ValueError("تنسيق البيانات غير صالح.")
        return data

    def client_ip(self) -> str:
        peer = self.client_address[0] if self.client_address else "unknown"
        try:
            peer_ip = ipaddress.ip_address(peer)
        except ValueError:
            return "unknown"
        # Trust forwarded IP headers only from explicitly configured reverse proxies.
        trusted_networks = []
        for cidr in TRUSTED_PROXY_IPS:
            try:
                trusted_networks.append(ipaddress.ip_network(cidr, strict=False))
            except ValueError:
                continue
        if any(peer_ip in network for network in trusted_networks):
            forwarded_chain = self.headers.get("X-Forwarded-For", "").split(",")
            # Walk from the trusted proxy inward; ignore spoofable entries to its left.
            for candidate in reversed(forwarded_chain):
                try:
                    candidate_ip = ipaddress.ip_address(candidate.strip())
                except ValueError:
                    continue
                if any(candidate_ip in network for network in trusted_networks):
                    continue
                return str(candidate_ip)
        return str(peer_ip)

    def record_auth_event(self, event_type: str, user_id: int | None = None) -> None:
        ip = self.client_ip()[:64]
        user_agent = self.headers.get("User-Agent", "")[:300]
        with get_conn() as conn:
            conn.execute(
                "INSERT INTO auth_events (user_id, event_type, ip_address, user_agent, created_at) VALUES (?, ?, ?, ?, ?)",
                (user_id, event_type, ip, user_agent, utc_now()),
            )
            cutoff = (datetime.now(timezone.utc) - timedelta(days=AUTH_LOG_RETENTION_DAYS)).isoformat(timespec="seconds")
            conn.execute("DELETE FROM auth_events WHERE created_at < ?", (cutoff,))

    def current_admin(self):
        auth = self.headers.get("Authorization", "")
        if not auth.startswith("Bearer "): return None
        token = auth[7:].strip()
        if not token: return None
        with get_conn() as conn:
            return conn.execute(
                "SELECT actor_user_id, actor_name, actor_role FROM admin_sessions WHERE token = ? AND expires_at > ?",
                (token, utc_now()),
            ).fetchone()

    def is_admin(self) -> bool:
        return self.current_admin() is not None

    def record_admin_audit(self, action: str, target: str = "") -> None:
        actor = self.current_admin()
        if not actor: return
        with get_conn() as conn:
            conn.execute(
                "INSERT INTO admin_audit_log (actor_user_id, actor_name, actor_role, action, target, created_at) VALUES (?, ?, ?, ?, ?, ?)",
                (actor["actor_user_id"], actor["actor_name"], actor["actor_role"], str(action)[:80], str(target)[:180], utc_now()),
            )

    def current_customer(self, conn: sqlite3.Connection):
        token = ""
        for part in self.headers.get("Cookie", "").split(";"):
            key, sep, value = part.strip().partition("=")
            if sep and key == USER_SESSION_COOKIE:
                token = value.strip()
                break
        if not token or len(token) > 128:
            return None
        token_hash = hashlib.sha256(token.encode("utf-8")).hexdigest()
        return conn.execute(
            """SELECT u.id, u.name, u.email
               FROM customer_sessions s JOIN users u ON u.id = s.user_id
               WHERE s.token_hash = ? AND s.expires_at > ?""",
            (token_hash, utc_now()),
        ).fetchone()

    def customer_cookie(self, token: str, max_age: int) -> str:
        secure = self.headers.get("X-Forwarded-Proto", "").lower() == "https" or self.headers.get("Origin", "").lower().startswith("https://")
        value = f"{USER_SESSION_COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}"
        return value + ("; Secure" if secure else "")

    def auth_rate_limited(self, key: str) -> bool:
        cutoff = (datetime.now(timezone.utc) - timedelta(seconds=LOGIN_WINDOW_SEC)).isoformat(timespec="seconds")
        ip = key.rsplit(":", 1)[0]
        with get_conn() as conn:
            count = conn.execute(
                "SELECT COUNT(*) FROM auth_events WHERE ip_address = ? AND event_type IN ('login_failed', 'register_failed') AND created_at >= ?",
                (ip, cutoff),
            ).fetchone()[0]
        return int(count) >= LOGIN_MAX_FAILS

    def record_auth_failure(self, key: str, event_type: str = "login_failed", user_id: int | None = None) -> None:
        self.record_auth_event(event_type, user_id)

    def admin_auth_rate_limited(self) -> bool:
        cutoff = (datetime.now(timezone.utc) - timedelta(seconds=LOGIN_WINDOW_SEC)).isoformat(timespec="seconds")
        with get_conn() as conn:
            count = conn.execute(
                "SELECT COUNT(*) FROM auth_events WHERE ip_address = ? AND event_type = 'admin_login_failed' AND created_at >= ?",
                (self.client_ip(), cutoff),
            ).fetchone()[0]
        return int(count) >= LOGIN_MAX_FAILS

    def require_admin(self) -> bool:
        actor = self.current_admin()
        if not actor:
            self.send_json({"error": "غير مصرح — يرجى تسجيل الدخول أولاً."}, 401)
            return False
        permission = admin_permission_for_request(self.path, self.command)
        if permission == "owner.only" and actor["actor_role"] != "owner":
            self.send_json({"error": "هذه العملية متاحة لمالك المتجر فقط."}, 403)
            return False
        if not admin_role_allows(actor["actor_role"], permission):
            self.send_json({"error": "لا تملك الصلاحية اللازمة لهذه العملية."}, 403)
            return False
        return True

    # ---------------- Routing ----------------
    def do_GET(self) -> None:
        parsed = urlparse(self.path)
        path = unquote(parsed.path)
        qs = parse_qs(parsed.query)

        if path == "/api/admin/analytics":
            if self.require_admin(): return self.handle_admin_analytics()
            return
        if path == "/api/auth/me":
            with get_conn() as conn:
                user = self.current_customer(conn)
            return self.send_json({"user": dict(user) if user else None})
        if path == "/api/account/orders":
            return self.handle_customer_orders()
        if path == "/api/account/security-events":
            return self.handle_customer_security_events()
        if path == "/api/products":
            return self.handle_list_products(qs)
        if path == "/api/admin/products":
            if self.require_admin():
                return self.handle_admin_products(qs)
            return
        if path == "/api/settings":
            with get_conn() as conn:
                return self.send_json({"settings": get_settings(conn)})
        if re.match(r"^/api/products/[^/]+/reviews$", path):
            return self.handle_list_reviews(path.split("/")[3])
        if path.startswith("/api/products/"):
            return self.handle_get_product(path.split("/", 3)[3])
        if path == "/api/orders/track":
            return self.handle_track_order(qs)
        if path == "/api/admin/summary":
            if self.require_admin():
                return self.handle_admin_summary()
            return
        if path == "/api/admin/orders":
            if self.require_admin():
                return self.handle_admin_orders(qs)
            return
        if path == "/api/admin/orders/export":
            if self.require_admin():
                return self.handle_admin_orders_export(qs)
            return
        if path == "/api/admin/reports":
            if self.require_admin():
                return self.handle_admin_reports(qs)
            return
        if path == "/api/admin/customers":
            if self.require_admin():
                return self.handle_admin_customers(qs)
            return
        if path == "/api/admin/orders/alerts":
            if self.require_admin():
                return self.handle_admin_order_alerts(qs)
            return
        if re.match(r"^/api/admin/orders/\d+$", path):
            if self.require_admin():
                return self.handle_admin_order_detail(path.rsplit("/", 1)[1])
            return
        if re.match(r"^/api/admin/customers/[^/]+$", path):
            if self.require_admin():
                return self.handle_admin_customer_detail(path.rsplit("/", 1)[1])
            return
        if path == "/api/admin/me":
            if self.require_admin():
                actor = self.current_admin()
                role = actor["actor_role"]
                return self.send_json({"actor": {"name": actor["actor_name"], "role": role, "roleLabel": ADMIN_ROLE_LABELS.get(role, role)}, "permissions": sorted(ADMIN_ROLES.get(role, set())), "isOwner": role == "owner"})
            return
        if path == "/api/admin/staff":
            if self.require_admin(): return self.handle_admin_staff_list()
            return
        if path == "/api/admin/audit-log":
            if self.require_admin(): return self.handle_admin_audit_log()
            return
        if path == "/api/admin/auth-events":
            if self.require_admin():
                return self.handle_admin_auth_events()
            return
        if path == "/api/admin/newsletter":
            if self.require_admin():
                return self.handle_admin_newsletter()
            return
        if path == "/api/admin/coupons":
            if self.require_admin():
                return self.handle_admin_coupons()
            return
        if path == "/api/admin/messages":
            if self.require_admin():
                return self.handle_admin_messages()
            return
        if path == "/api/admin/reviews":
            if self.require_admin():
                return self.handle_admin_reviews()
            return
        if path.startswith("/api/"):
            return self.send_json({"error": "المسار غير موجود."}, 404)

        return self.serve_static(path)

    def do_POST(self) -> None:
        path = unquote(urlparse(self.path).path)
        if path.startswith("/api/admin/") and path not in {"/api/admin/login", "/api/admin/logout"}:
            self.record_admin_audit("post_attempt", path)
        if path == "/api/analytics/event":
            return self.handle_analytics_event()
        if path == "/api/auth/register":
            return self.handle_customer_register()
        if path == "/api/auth/login":
            return self.handle_customer_login()
        if path == "/api/auth/logout":
            return self.handle_customer_logout()
        if path == "/api/orders":
            return self.handle_create_order()
        if path == "/api/coupons/validate":
            return self.handle_validate_coupon()
        if re.match(r"^/api/products/[^/]+/reviews$", path):
            return self.handle_create_review(path.split("/")[3])
        if path == "/api/contact":
            return self.handle_contact()
        if path == "/api/newsletter":
            return self.handle_newsletter()
        if path == "/api/admin/login":
            return self.handle_admin_login()
        if path == "/api/admin/staff":
            if self.require_admin(): return self.handle_admin_staff_create()
            return
        if path == "/api/admin/2fa/setup":
            if self.require_admin(): return self.handle_admin_totp_setup()
            return
        if path == "/api/admin/2fa/verify":
            if self.require_admin(): return self.handle_admin_totp_verify()
            return
        if path == "/api/admin/logout":
            return self.handle_admin_logout()
        if path == "/api/admin/upload":
            if self.require_admin():
                return self.handle_upload_image()
            return
        if path == "/api/admin/products":
            if self.require_admin():
                return self.handle_create_product()
            return
        if path == "/api/admin/coupons":
            if self.require_admin():
                return self.handle_create_coupon()
            return
        if re.match(r"^/api/admin/orders/\d+/notes$", path):
            if self.require_admin():
                return self.handle_add_order_note(path.split("/")[4])
            return
        return self.send_json({"error": "المسار غير موجود."}, 404)

    def do_PATCH(self) -> None:
        path = unquote(urlparse(self.path).path)
        if path.startswith("/api/admin/") and path not in {"/api/admin/login", "/api/admin/logout"}:
            self.record_admin_audit("patch_attempt", path)
        if re.fullmatch(r"/api/admin/staff/\d+", path):
            if self.require_admin(): return self.handle_admin_staff_update(path.rsplit("/", 1)[1])
            return
        if path.startswith("/api/admin/orders/"):
            if self.require_admin():
                return self.handle_update_order(path.split("/", 4)[4])
            return
        if path.startswith("/api/admin/products/"):
            if self.require_admin():
                return self.handle_update_product(path.split("/", 4)[4])
            return
        if path.startswith("/api/admin/messages/"):
            if self.require_admin():
                return self.handle_update_message(path.rsplit("/", 1)[1])
            return
        if path.startswith("/api/admin/coupons/"):
            if self.require_admin():
                return self.handle_update_coupon(path.rsplit("/", 1)[1])
            return
        if path == "/api/admin/settings":
            if self.require_admin():
                return self.handle_update_settings()
            return
        return self.send_json({"error": "المسار غير موجود."}, 404)

    def do_DELETE(self) -> None:
        path = unquote(urlparse(self.path).path)
        if path.startswith("/api/admin/") and path not in {"/api/admin/login", "/api/admin/logout"}:
            self.record_admin_audit("delete_attempt", path)
        if path.startswith("/api/admin/products/"):
            if self.require_admin():
                return self.handle_delete_product(path.split("/", 4)[4])
            return
        if path.startswith("/api/admin/coupons/"):
            if self.require_admin():
                return self.handle_delete_coupon(path.split("/", 4)[4])
            return
        if path.startswith("/api/admin/reviews/"):
            if self.require_admin():
                return self.handle_delete_review(path.split("/", 4)[4])
            return
        if path.startswith("/api/admin/messages/"):
            if self.require_admin():
                return self.handle_delete_message(path.rsplit("/", 1)[1])
            return
        if path.startswith("/api/admin/newsletter/"):
            if self.require_admin():
                return self.handle_delete_newsletter(path.rsplit("/", 1)[1])
            return
        return self.send_json({"error": "المسار غير موجود."}, 404)

    # ---------------- Public API ----------------
    def handle_list_products(self, qs: dict) -> None:
        category = (qs.get("category") or [""])[0].strip()
        q = (qs.get("q") or [""])[0].strip()
        clauses = []
        params: list = []
        if category and category != "all":
            clauses.append("category = ?")
            params.append(category)
        if q:
            like = f"%{q}%"
            clauses.append(
                "(name LIKE ? OR short_notes LIKE ? OR description LIKE ? OR top_notes LIKE ? OR heart_notes LIKE ? OR base_notes LIKE ?)"
            )
            params.extend([like] * 6)
        clauses.append("archived = 0")
        sql = "SELECT * FROM products"
        if clauses:
            sql += " WHERE " + " AND ".join(clauses)
        sql += " ORDER BY featured DESC, created_at ASC"
        with get_conn() as conn:
            rows = conn.execute(sql, params).fetchall()
        self.send_json({"products": [row_to_product(r) for r in rows]})

    def handle_get_product(self, product_id: str) -> None:
        with get_conn() as conn:
            row = conn.execute("SELECT * FROM products WHERE id = ? AND archived = 0", (product_id,)).fetchone()
        if not row:
            return self.send_json({"error": "العطر غير موجود."}, 404)
        self.send_json({"product": row_to_product(row)})

    def delivered_order_for_product(self, conn: sqlite3.Connection, user_id: int, product_id: str):
        rows = conn.execute(
            "SELECT id, items_json FROM orders WHERE user_id = ? AND status = 'delivered' ORDER BY id DESC",
            (user_id,),
        ).fetchall()
        for order in rows:
            try:
                items = json.loads(order["items_json"] or "[]")
            except (TypeError, json.JSONDecodeError):
                continue
            if any(isinstance(item, dict) and str(item.get("id", "")) == product_id for item in items):
                return order["id"]
        return None

    def handle_list_reviews(self, product_id: str) -> None:
        with get_conn() as conn:
            user = self.current_customer(conn)
            rows = conn.execute(
                "SELECT id, author, rating, comment, created_at, user_id FROM reviews WHERE product_id = ? AND user_id IS NOT NULL ORDER BY id DESC",
                (product_id,),
            ).fetchall()
            already_reviewed = bool(user and conn.execute(
                "SELECT 1 FROM reviews WHERE product_id = ? AND user_id = ?",
                (product_id, user["id"]),
            ).fetchone())
            eligible_order_id = self.delivered_order_for_product(conn, user["id"], product_id) if user else None
        reviews = [
            {
                "id": r["id"], "author": r["author"], "rating": r["rating"],
                "comment": r["comment"], "createdAt": r["created_at"],
                "verifiedPurchase": bool(r["user_id"]),
            }
            for r in rows
        ]
        avg = round(sum(r["rating"] for r in reviews) / len(reviews), 1) if reviews else 0
        message = ""
        if not user:
            message = "سجّل الدخول بحسابك الذي استخدمته عند الطلب لإضافة تقييم."
        elif already_reviewed:
            message = "لقد أضفت تقييمك لهذا العطر من قبل."
        elif not eligible_order_id:
            message = "يمكنك تقييم هذا العطر بعد استلام طلبك."
        self.send_json({
            "reviews": reviews, "average": avg, "count": len(reviews),
            "canReview": bool(user and eligible_order_id and not already_reviewed),
            "alreadyReviewed": already_reviewed, "reviewMessage": message,
        })

    def handle_create_review(self, product_id: str) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        comment = str(data.get("comment", "")).strip()
        try:
            rating = int(data.get("rating", 0))
        except (TypeError, ValueError):
            rating = 0
        if rating < 1 or rating > 5:
            return self.send_json({"error": "اختر تقييماً من 1 إلى 5 نجوم."}, 400)
        if len(comment) < 5 or len(comment) > 2000:
            return self.send_json({"error": "اكتب رأيك من 5 إلى 2000 حرف."}, 400)

        with get_conn() as conn:
            user = self.current_customer(conn)
            if not user:
                return self.send_json({"error": "يجب تسجيل الدخول قبل إضافة تقييم."}, 401)
            if not conn.execute("SELECT 1 FROM products WHERE id = ?", (product_id,)).fetchone():
                return self.send_json({"error": "العطر غير موجود."}, 404)
            order_id = self.delivered_order_for_product(conn, user["id"], product_id)
            if not order_id:
                return self.send_json({"error": "التقييم متاح فقط لمن طلب هذا العطر واستلمه بالفعل."}, 403)
            try:
                cur = conn.execute(
                    """INSERT INTO reviews
                       (product_id, author, rating, comment, created_at, user_id, order_id)
                       VALUES (?, ?, ?, ?, ?, ?, ?)""",
                    (product_id, user["name"], rating, comment, utc_now(), user["id"], order_id),
                )
            except sqlite3.IntegrityError:
                return self.send_json({"error": "سبق أن أضفت تقييماً لهذا العطر."}, 409)
            rid = cur.lastrowid
        self.send_json({"id": rid, "ok": True, "verifiedPurchase": True}, 201)

    def handle_customer_register(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        name = str(data.get("name", "")).strip()
        email = str(data.get("email", "")).strip().lower()
        password = str(data.get("password", ""))
        if len(name) < 3 or len(name) > 80:
            return self.send_json({"error": "اكتب اسماً صحيحاً (3 إلى 80 حرفاً)."}, 400)
        if not EMAIL_RE.match(email) or len(email) > 254:
            return self.send_json({"error": "اكتب بريداً إلكترونياً صحيحاً."}, 400)
        if len(password) < 10 or len(password) > 200:
            return self.send_json({"error": "يجب ألا تقل كلمة المرور عن 10 أحرف."}, 400)
        key = f"{self.client_ip()}:{email}"
        if self.auth_rate_limited(key):
            return self.send_json({"error": "محاولات كثيرة. انتظر 5 دقائق ثم حاول مجدداً."}, 429)
        token = secrets.token_urlsafe(32)
        expires = (datetime.now(timezone.utc) + timedelta(days=USER_SESSION_DAYS)).isoformat(timespec="seconds")
        try:
            with get_conn() as conn:
                cur = conn.execute(
                    "INSERT INTO users (name, email, password_hash, created_at) VALUES (?, ?, ?, ?)",
                    (name, email, hash_customer_password(password), utc_now()),
                )
                user_id = cur.lastrowid
                conn.execute(
                    "INSERT INTO customer_sessions (token_hash, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)",
                    (hashlib.sha256(token.encode("utf-8")).hexdigest(), user_id, utc_now(), expires),
                )
        except sqlite3.IntegrityError:
            self.record_auth_failure(key, "register_failed")
            return self.send_json({"error": "هذا البريد مسجّل بالفعل. سجّل الدخول بدلاً من إنشاء حساب جديد."}, 409)
        self.record_auth_event("register_success", user_id)
        return self.send_json(
            {"ok": True, "user": {"id": user_id, "name": name, "email": email}},
            201, {"Set-Cookie": self.customer_cookie(token, USER_SESSION_DAYS * 86400)},
        )

    def handle_customer_login(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        email = str(data.get("email", "")).strip().lower()
        password = str(data.get("password", ""))
        key = f"{self.client_ip()}:{email}"
        if self.auth_rate_limited(key):
            return self.send_json({"error": "محاولات كثيرة. انتظر 5 دقائق ثم حاول مجدداً."}, 429)
        with get_conn() as conn:
            user = conn.execute("SELECT id, name, email, password_hash FROM users WHERE email = ? COLLATE NOCASE", (email,)).fetchone()
            if not user or not verify_customer_password(password, user["password_hash"]):
                self.record_auth_failure(key, "login_failed", user["id"] if user else None)
                return self.send_json({"error": "البريد الإلكتروني أو كلمة المرور غير صحيحة."}, 401)
            token = secrets.token_urlsafe(32)
            expires = (datetime.now(timezone.utc) + timedelta(days=USER_SESSION_DAYS)).isoformat(timespec="seconds")
            conn.execute(
                "INSERT INTO customer_sessions (token_hash, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)",
                (hashlib.sha256(token.encode("utf-8")).hexdigest(), user["id"], utc_now(), expires),
            )
        self.record_auth_event("login_success", user["id"])
        return self.send_json(
            {"ok": True, "user": {"id": user["id"], "name": user["name"], "email": user["email"]}},
            200, {"Set-Cookie": self.customer_cookie(token, USER_SESSION_DAYS * 86400)},
        )

    def handle_customer_logout(self) -> None:
        token = ""
        for part in self.headers.get("Cookie", "").split(";"):
            key, sep, value = part.strip().partition("=")
            if sep and key == USER_SESSION_COOKIE:
                token = value.strip()
                break
        if token:
            token_hash = hashlib.sha256(token.encode("utf-8")).hexdigest()
            with get_conn() as conn:
                session = conn.execute("SELECT user_id FROM customer_sessions WHERE token_hash = ?", (token_hash,)).fetchone()
                conn.execute("DELETE FROM customer_sessions WHERE token_hash = ?", (token_hash,))
            if session:
                self.record_auth_event("logout", session["user_id"])
        return self.send_json({"ok": True}, 200, {"Set-Cookie": self.customer_cookie("", 0)})

    def handle_customer_security_events(self) -> None:
        with get_conn() as conn:
            user = self.current_customer(conn)
            if not user:
                return self.send_json({"error": "يرجى تسجيل الدخول أولاً."}, 401)
            rows = conn.execute(
                """SELECT event_type, ip_address, user_agent, created_at
                   FROM auth_events WHERE user_id = ?
                   AND event_type IN ('login_success', 'login_failed', 'register_success', 'logout')
                   ORDER BY id DESC LIMIT 10""",
                (user["id"],),
            ).fetchall()
        labels = {"login_success": "تسجيل دخول ناجح", "login_failed": "محاولة دخول فاشلة", "register_success": "إنشاء الحساب", "logout": "تسجيل خروج"}
        self.send_json({"events": [
            {"event": labels.get(r["event_type"], "نشاط الحساب"), "ip": r["ip_address"],
             "device": r["user_agent"], "createdAt": r["created_at"]}
            for r in rows
        ]})

    def handle_customer_orders(self) -> None:
        with get_conn() as conn:
            user = self.current_customer(conn)
            if not user:
                return self.send_json({"error": "يرجى تسجيل الدخول أولاً."}, 401)
            rows = conn.execute(
                "SELECT id, items_json, total, status, created_at FROM orders WHERE user_id = ? ORDER BY id DESC LIMIT 50",
                (user["id"],),
            ).fetchall()
        orders = []
        for row in rows:
            try:
                items = json.loads(row["items_json"] or "[]")
            except (TypeError, json.JSONDecodeError):
                items = []
            orders.append({
                "id": row["id"], "items": items, "total": row["total"],
                "status": row["status"], "createdAt": row["created_at"],
            })
        self.send_json({"orders": orders})

    def handle_validate_coupon(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        code = str(data.get("code", "")).strip().upper()
        with get_conn() as conn:
            row = conn.execute("SELECT code, percent, active, expires_at, usage_limit FROM coupons WHERE code = ? AND active = 1", (code,)).fetchone()
            used = int(conn.execute("SELECT COUNT(*) FROM orders WHERE discount_code = ? AND status != 'cancelled'", (code,)).fetchone()[0])
        if not coupon_is_usable(row, used):
            return self.send_json({"error": "كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام."}, 404)
        self.send_json({"code": row["code"], "percent": row["percent"]})

    def handle_create_order(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        name = str(data.get("name", "")).strip()
        phone = normalize_phone(str(data.get("phone", "")))
        gov = str(data.get("governorate", "")).strip()
        address = str(data.get("address", "")).strip()
        notes = str(data.get("notes", "")).strip()
        gift_message = str(data.get("giftMessage", "")).strip()
        is_gift = bool(data.get("isGift", False))
        coupon_code = str(data.get("couponCode", "")).strip().upper()
        if len(notes) > 2000 or len(gift_message) > 1000:
            return self.send_json({"error": "الملاحظات أو رسالة الهدية أطول من المسموح."}, 400)
        items = data.get("items")

        if len(name) < 3:
            return self.send_json({"error": "اكتب الاسم الكامل."}, 400)
        if not EG_PHONE_RE.match(phone):
            return self.send_json({"error": "اكتب رقم موبايل مصري صحيح (مثال: 01xxxxxxxxx)."}, 400)
        if not gov:
            return self.send_json({"error": "اختر المحافظة."}, 400)
        if len(address) < 8:
            return self.send_json({"error": "اكتب العنوان بالتفصيل."}, 400)
        if not isinstance(items, list) or len(items) == 0:
            return self.send_json({"error": "السلة فارغة."}, 400)

        normalized_items = []
        subtotal = 0
        stock_needed: dict[str, int] = {}

        with get_conn() as conn:
            conn.execute("BEGIN IMMEDIATE")
            try:
                customer = self.current_customer(conn)
                if customer:
                    name = customer["name"]
                for raw in items:
                    if not isinstance(raw, dict):
                        raise ValueError("بيانات المنتج غير صالحة.")
                    pid = str(raw.get("id", "")).strip()
                    size = str(raw.get("size", "")).strip()
                    try:
                        qty = int(raw.get("qty", 0))
                    except (TypeError, ValueError):
                        raise ValueError("كمية غير صالحة.")
                    if size not in {"50", "100"} or qty < 1 or qty > 20:
                        raise ValueError("حجم أو كمية غير صالحة.")

                    row = conn.execute(
                        "SELECT id, name, price_50, price_100, stock FROM products WHERE id = ? AND archived = 0",
                        (pid,),
                    ).fetchone()
                    if not row:
                        raise ValueError(f"المنتج غير موجود: {pid}")

                    needed = stock_needed.get(pid, 0) + qty
                    if needed > row["stock"]:
                        raise ValueError(f"المخزون غير كافٍ لعطر «{row['name']}» (المتوفر: {row['stock']}).")
                    stock_needed[pid] = needed

                    unit_price = row["price_50"] if size == "50" else row["price_100"]
                    line_total = unit_price * qty
                    subtotal += line_total
                    normalized_items.append(
                        {
                            "id": row["id"],
                            "name": row["name"],
                            "size": int(size),
                            "qty": qty,
                            "unitPrice": unit_price,
                            "lineTotal": line_total,
                        }
                    )

                discount_amount = 0
                applied_code = ""
                if coupon_code:
                    c_row = conn.execute(
                        "SELECT code, percent, active, expires_at, usage_limit FROM coupons WHERE code = ? AND active = 1",
                        (coupon_code,),
                    ).fetchone()
                    used = int(conn.execute("SELECT COUNT(*) FROM orders WHERE discount_code = ? AND status != 'cancelled'", (coupon_code,)).fetchone()[0])
                    if not coupon_is_usable(c_row, used):
                        raise ValueError("كود الخصم غير صحيح أو منتهي الصلاحية أو بلغ حد الاستخدام.")
                    applied_code = c_row["code"]
                    discount_amount = round(subtotal * c_row["percent"] / 100)

                site_cfg = get_settings(conn)
                free_ship = max(0, int(site_cfg.get("free_shipping_threshold") or FREE_SHIPPING_THRESHOLD))
                ship_cost = max(0, int(site_cfg.get("shipping_fee") or SHIPPING_FEE))
                discounted_sub = max(0, subtotal - discount_amount)
                shipping_fee = 0 if discounted_sub >= free_ship else ship_cost
                total = discounted_sub + shipping_fee

                for pid, needed in stock_needed.items():
                    conn.execute("UPDATE products SET stock = stock - ? WHERE id = ?", (needed, pid))

                cur = conn.execute(
                    """
                    INSERT INTO orders (
                        customer_name, phone, governorate, address, notes, gift_message, is_gift,
                        items_json, subtotal, discount_code, discount_amount,
                        shipping_fee, total, status, created_at, user_id
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'new', ?, ?)
                    """,
                    (
                        name, phone, gov, address, notes, gift_message, 1 if is_gift else 0,
                        json.dumps(normalized_items, ensure_ascii=False),
                        subtotal, applied_code, discount_amount,
                        shipping_fee, total, utc_now(), customer["id"] if customer else None,
                    ),
                )
                order_id = cur.lastrowid
                conn.execute("INSERT INTO order_status_history (order_id, old_status, new_status, note, created_at) VALUES (?, '', 'new', 'تم إنشاء الطلب', ?)", (order_id, utc_now()))
                conn.commit()
            except ValueError as exc:
                conn.rollback()
                return self.send_json({"error": str(exc)}, 400)

        notify_telegram(order_id, name, phone, gov, total, normalized_items)
        self.send_json(
            {
                "orderId": order_id,
                "subtotal": subtotal,
                "discountCode": applied_code,
                "discountAmount": discount_amount,
                "shippingFee": shipping_fee,
                "total": total,
                "status": "new",
            },
            201,
        )

    def handle_track_order(self, qs: dict) -> None:
        raw_id = (qs.get("id") or [""])[0].strip().lstrip("#")
        phone = normalize_phone((qs.get("phone") or [""])[0])
        try:
            order_id = int(raw_id)
        except ValueError:
            return self.send_json({"error": "أدخل رقم طلب صحيح."}, 400)
        if not EG_PHONE_RE.match(phone):
            return self.send_json({"error": "أدخل رقم الموبايل المستخدم في الطلب."}, 400)

        with get_conn() as conn:
            row = conn.execute(
                "SELECT id, customer_name, governorate, items_json, subtotal, discount_amount, shipping_fee, total, status, created_at FROM orders WHERE id = ? AND phone = ?",
                (order_id, phone),
            ).fetchone()
        if not row:
            return self.send_json({"error": "لم نجد طلباً مطابقاً لهذا الرقم والموبايل."}, 404)

        self.send_json(
            {
                "order": {
                    "id": row["id"],
                    "name": row["customer_name"],
                    "governorate": row["governorate"],
                    "items": json.loads(row["items_json"]),
                    "subtotal": row["subtotal"],
                    "discountAmount": row["discount_amount"],
                    "shippingFee": row["shipping_fee"],
                    "total": row["total"],
                    "status": row["status"],
                    "createdAt": row["created_at"],
                }
            }
        )

    def handle_contact(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        name = str(data.get("name", "")).strip()
        phone = normalize_phone(str(data.get("phone", "")))
        email = str(data.get("email", "")).strip()
        message = str(data.get("message", "")).strip()

        if len(name) < 2:
            return self.send_json({"error": "اكتب اسمك."}, 400)
        if len(message) < 5:
            return self.send_json({"error": "اكتب رسالتك بوضوح."}, 400)

        with get_conn() as conn:
            conn.execute(
                "INSERT INTO messages (name, phone, email, message, created_at) VALUES (?, ?, ?, ?, ?)",
                (name, phone, email, message, utc_now()),
            )
        self.send_json({"ok": True, "message": "وصلت رسالتك بنجاح، سنتواصل معك قريباً."}, 201)

    def handle_newsletter(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        email = str(data.get("email", "")).strip().lower()
        if not EMAIL_RE.match(email):
            return self.send_json({"error": "اكتب بريداً إلكترونياً صحيحاً."}, 400)

        with get_conn() as conn:
            conn.execute(
                "INSERT OR IGNORE INTO newsletter (email, created_at) VALUES (?, ?)",
                (email, utc_now()),
            )
        self.send_json({"ok": True, "message": "تم تسجيل بريدك بنجاح في القائمة الموسمية."}, 201)

    # ---------------- Admin API ----------------
    def handle_admin_login(self) -> None:
        if self.admin_auth_rate_limited():
            return self.send_json(
                {"error": "محاولات كثيرة خاطئة. انتظر 5 دقائق وحاول مرة أخرى."}, 429
            )

        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        password = str(data.get("password", ""))
        username = str(data.get("username", "")).strip().lower()
        otp = str(data.get("otp", "")).strip()
        actor_id, actor_name, actor_role = None, "مالك المتجر", "owner"
        if username:
            with get_conn() as conn:
                staff = conn.execute("SELECT * FROM admin_users WHERE username = ? AND active = 1", (username,)).fetchone()
                if not staff or not verify_customer_password(password, staff["password_hash"]):
                    self.record_auth_event("admin_login_failed")
                    return self.send_json({"error": "بيانات الدخول غير صحيحة."}, 401)
                if not staff["totp_secret"] or not verify_totp(staff["totp_secret"], otp):
                    self.record_auth_event("admin_login_failed")
                    return self.send_json({"error": "أدخل رمز التحقق الصحيح من تطبيق المصادقة."}, 401)
                if not staff["totp_enabled"]:
                    conn.execute("UPDATE admin_users SET totp_enabled = 1, updated_at = ? WHERE id = ?", (utc_now(), staff["id"]))
                actor_id, actor_name, actor_role = staff["id"], staff["display_name"], staff["role"]
        else:
            if not hmac.compare_digest(password, ADMIN_PASSWORD):
                self.record_auth_event("admin_login_failed")
                return self.send_json({"error": "كلمة المرور غير صحيحة."}, 401)
            if not ADMIN_PASSWORD:
                return self.send_json({"error": "تسجيل دخول الإدارة غير مهيأ على الخادم."}, 503)
            with get_conn() as conn:
                owner_totp = conn.execute("SELECT secret, enabled FROM admin_totp_settings WHERE id = 1").fetchone()
                if owner_totp and owner_totp["enabled"] and not verify_totp(owner_totp["secret"], otp):
                    return self.send_json({"error": "أدخل رمز التحقق المكوّن من 6 أرقام."}, 401)

        token = secrets.token_urlsafe(32)
        expires_at = (datetime.now(timezone.utc) + timedelta(hours=12)).isoformat(timespec="seconds")
        with get_conn() as conn:
            conn.execute(
                "INSERT INTO admin_sessions (token, created_at, expires_at, actor_user_id, actor_name, actor_role) VALUES (?, ?, ?, ?, ?, ?)",
                (token, utc_now(), expires_at, actor_id, actor_name, actor_role),
            )
        self.record_auth_event("admin_login_success")
        self.send_json({"token": token, "expiresAt": expires_at, "actor": {"name": actor_name, "role": actor_role}})

    def handle_analytics_event(self) -> None:
        if not ANALYTICS_ENABLED: return self.send_json({"error": "القياس غير مفعّل."}, 404)
        if self.headers.get("Authorization"): return self.send_json({"ok": True}, 200)
        agent = self.headers.get("User-Agent", "").lower()
        if any(marker in agent for marker in ("bot", "crawler", "spider", "slurp", "headless", "preview")): return self.send_json({"ok": True}, 200)
        try: data = self.read_json(max_bytes=3000)
        except (ValueError, json.JSONDecodeError) as exc: return self.send_json({"error": str(exc)}, 400)
        visitor_id = str(data.get("visitorId", ""))
        path = str(data.get("path", ""))
        event_type = str(data.get("type", "pageview"))
        if not re.fullmatch(r"[0-9a-fA-F-]{36}", visitor_id): return self.send_json({"error": "معرّف المتصفح غير صالح."}, 400)
        if not path.startswith("/") or "?" in path or "#" in path or len(path) > 200 or path.startswith(("/api/", "/admin", "/.")): return self.send_json({"ok": True}, 204)
        if event_type not in {"pageview", "heartbeat"}: return self.send_json({"error": "نوع الحدث غير صالح."}, 400)
        visitor_hash = hashlib.sha256(visitor_id.encode("utf-8")).hexdigest()
        now = utc_now()
        with get_conn() as conn:
            conn.execute("INSERT OR IGNORE INTO analytics_meta (id, start_date) VALUES (1, ?)", (datetime.now(CAIRO_TZ).date().isoformat(),))
            aggregate_expired_analytics(conn)
            conn.execute("INSERT INTO analytics_events (visitor_hash, path, event_type, created_at) VALUES (?, ?, ?, ?)", (visitor_hash, path, event_type, now))
        return self.send_json({"ok": True}, 202)

    def handle_admin_analytics(self) -> None:
        if not ANALYTICS_ENABLED: return self.send_json({"enabled": False, "startDate": None, "onlineBrowsers": 0, "daily": []})
        today = datetime.now(CAIRO_TZ).date()
        cutoff_date = today - timedelta(days=90)
        cutoff_utc = datetime.combine(cutoff_date, datetime.min.time(), tzinfo=CAIRO_TZ).astimezone(timezone.utc).isoformat(timespec="seconds")
        with get_conn() as conn:
            conn.execute("BEGIN IMMEDIATE")
            old = conn.execute("SELECT visitor_hash, event_type, created_at FROM analytics_events WHERE created_at < ?", (cutoff_utc,)).fetchall()
            buckets = {}
            for event in old:
                day = datetime.fromisoformat(event["created_at"]).astimezone(CAIRO_TZ).date().isoformat()
                bucket = buckets.setdefault(day, {"views": 0, "visitors": set()})
                if event["event_type"] == "pageview": bucket["views"] += 1; bucket["visitors"].add(event["visitor_hash"])
            for day, bucket in buckets.items():
                conn.execute("INSERT INTO analytics_daily (cairo_date, page_views, browsers) VALUES (?, ?, ?) ON CONFLICT(cairo_date) DO UPDATE SET page_views = page_views + excluded.page_views, browsers = browsers + excluded.browsers", (day, bucket["views"], len(bucket["visitors"])))
            if old: conn.execute("DELETE FROM analytics_events WHERE created_at < ?", (cutoff_utc,))
            start = conn.execute("SELECT start_date FROM analytics_meta WHERE id = 1").fetchone()
            online_cutoff = (datetime.now(timezone.utc) - timedelta(seconds=90)).isoformat(timespec="seconds")
            online = conn.execute("SELECT COUNT(DISTINCT visitor_hash) FROM analytics_events WHERE event_type = 'heartbeat' AND created_at >= ?", (online_cutoff,)).fetchone()[0]
            from_date = (today - timedelta(days=29)).isoformat()
            daily_rows = conn.execute("SELECT cairo_date, page_views, browsers FROM analytics_daily WHERE cairo_date >= ? ORDER BY cairo_date", (from_date,)).fetchall()
            recent = conn.execute("SELECT visitor_hash, event_type, created_at FROM analytics_events WHERE created_at >= ?", (datetime.combine(today - timedelta(days=29), datetime.min.time(), tzinfo=CAIRO_TZ).astimezone(timezone.utc).isoformat(timespec="seconds"),)).fetchall()
        daily = {row["cairo_date"]: {"date": row["cairo_date"], "views": int(row["page_views"]), "browsers": int(row["browsers"])} for row in daily_rows}
        for event in recent:
            if event["event_type"] != "pageview": continue
            day = datetime.fromisoformat(event["created_at"]).astimezone(CAIRO_TZ).date().isoformat()
            bucket = daily.setdefault(day, {"date": day, "views": 0, "browsers": 0, "_visitors": set()})
            bucket["views"] += 1
            bucket.setdefault("_visitors", set()).add(event["visitor_hash"])
        for bucket in daily.values():
            if "_visitors" in bucket: bucket["browsers"] += len(bucket.pop("_visitors"))
        self.send_json({"enabled": True, "startDate": start["start_date"] if start else None, "onlineBrowsers": int(online), "daily": [daily[key] for key in sorted(daily)]})
    def handle_admin_staff_list(self) -> None:
        with get_conn() as conn:
            rows = conn.execute("SELECT id, username, display_name, role, totp_enabled, active, created_at FROM admin_users ORDER BY id DESC").fetchall()
        self.send_json({"staff": [{"id": r["id"], "username": r["username"], "name": r["display_name"], "role": r["role"], "roleLabel": ADMIN_ROLE_LABELS.get(r["role"], r["role"]), "twoFactorEnabled": bool(r["totp_enabled"]), "active": bool(r["active"]), "createdAt": r["created_at"]} for r in rows],
                        "roles": [{"id": k, "label": v} for k, v in ADMIN_ROLE_LABELS.items() if k != "owner"]})

    def handle_admin_staff_create(self) -> None:
        try: data = self.read_json(max_bytes=8000)
        except ValueError as exc: return self.send_json({"error": str(exc)}, 400)
        username = str(data.get("username", "")).strip().lower()
        name = str(data.get("name", "")).strip()
        password = str(data.get("password", ""))
        role = str(data.get("role", "orders"))
        if not re.fullmatch(r"[a-zA-Z0-9._-]{3,40}", username): return self.send_json({"error": "اسم المستخدم يجب أن يكون 3-40 حرفاً إنجليزياً أو رقماً أو . _ -."}, 400)
        if not 2 <= len(name) <= 80: return self.send_json({"error": "اكتب اسماً من حرفين إلى 80 حرفاً."}, 400)
        if len(password) < 12 or len(password) > 200: return self.send_json({"error": "كلمة مرور الموظف يجب ألا تقل عن 12 حرفاً."}, 400)
        if role not in ADMIN_ROLES or role == "owner": return self.send_json({"error": "الدور المحدد غير صالح."}, 400)
        secret, now = generate_totp_secret(), utc_now()
        try:
            with get_conn() as conn:
                cur = conn.execute("INSERT INTO admin_users (username, display_name, password_hash, role, totp_secret, totp_enabled, active, created_at, updated_at) VALUES (?, ?, ?, ?, ?, 0, 1, ?, ?)", (username, name, admin_password_hash(password), role, secret, now, now))
                staff_id = cur.lastrowid
        except sqlite3.IntegrityError: return self.send_json({"error": "اسم المستخدم مستخدم بالفعل."}, 409)
        self.record_admin_audit("staff_created", f"user_id={staff_id}; role={role}")
        self.send_json({"ok": True, "staffId": staff_id, "username": username, "totpSecret": secret, "otpauthUri": admin_totp_uri(secret, username), "instruction": "اعرض هذا السر للموظف مرة واحدة ليضيفه إلى تطبيق مصادقة. سيُفعّل الحساب عند أول دخول برمز صحيح."}, 201)

    def handle_admin_staff_update(self, raw_id: str) -> None:
        try: staff_id, data = int(raw_id), self.read_json(max_bytes=4000)
        except (ValueError, TypeError): return self.send_json({"error": "بيانات الموظف غير صالحة."}, 400)
        updates, params = [], []
        if "active" in data: updates.append("active = ?"); params.append(1 if data["active"] else 0)
        if "role" in data:
            role = str(data["role"])
            if role not in ADMIN_ROLES or role == "owner": return self.send_json({"error": "الدور المحدد غير صالح."}, 400)
            updates.append("role = ?"); params.append(role)
        if "password" in data:
            password = str(data["password"])
            if len(password) < 12 or len(password) > 200: return self.send_json({"error": "كلمة المرور الجديدة يجب ألا تقل عن 12 حرفاً."}, 400)
            updates.append("password_hash = ?"); params.append(admin_password_hash(password))
        if not updates: return self.send_json({"error": "لا توجد بيانات للتحديث."}, 400)
        updates.append("updated_at = ?"); params.extend([utc_now(), staff_id])
        with get_conn() as conn:
            cur = conn.execute("UPDATE admin_users SET " + ", ".join(updates) + " WHERE id = ?", params)
            if not cur.rowcount: return self.send_json({"error": "الموظف غير موجود."}, 404)
            conn.execute("DELETE FROM admin_sessions WHERE actor_user_id = ?", (staff_id,))
        self.record_admin_audit("staff_updated", f"user_id={staff_id}")
        self.send_json({"ok": True})

    def handle_admin_audit_log(self) -> None:
        with get_conn() as conn:
            rows = conn.execute("SELECT id, actor_name, actor_role, action, target, created_at FROM admin_audit_log ORDER BY id DESC LIMIT 300").fetchall()
        self.send_json({"events": [{"id": r["id"], "actor": r["actor_name"], "role": ADMIN_ROLE_LABELS.get(r["actor_role"], r["actor_role"]), "action": r["action"], "target": r["target"], "createdAt": r["created_at"]} for r in rows]})

    def handle_admin_totp_setup(self) -> None:
        secret = generate_totp_secret()
        with get_conn() as conn:
            conn.execute("INSERT INTO admin_totp_settings (id, secret, enabled, updated_at) VALUES (1, ?, 0, ?) ON CONFLICT(id) DO UPDATE SET secret = excluded.secret, enabled = 0, updated_at = excluded.updated_at", (secret, utc_now()))
        self.send_json({"secret": secret, "otpauthUri": admin_totp_uri(secret, "owner"), "instruction": "أضف الحساب إلى تطبيق المصادقة ثم أدخل الرمز الحالي لتفعيل التحقق بخطوتين."})

    def handle_admin_totp_verify(self) -> None:
        try: data = self.read_json(max_bytes=2000)
        except ValueError as exc: return self.send_json({"error": str(exc)}, 400)
        with get_conn() as conn:
            row = conn.execute("SELECT secret FROM admin_totp_settings WHERE id = 1").fetchone()
            if not row or not verify_totp(row["secret"], str(data.get("code", ""))): return self.send_json({"error": "رمز التحقق غير صحيح."}, 400)
            conn.execute("UPDATE admin_totp_settings SET enabled = 1, updated_at = ? WHERE id = 1", (utc_now(),))
        self.record_admin_audit("owner_two_factor_enabled")
        self.send_json({"ok": True, "enabled": True})
    def handle_admin_logout(self) -> None:
        auth = self.headers.get("Authorization", "")
        token = auth[7:].strip() if auth.startswith("Bearer ") else ""
        if token:
            with get_conn() as conn:
                conn.execute("DELETE FROM admin_sessions WHERE token = ?", (token,))
            self.record_auth_event("admin_logout")
        self.send_json({"ok": True})

    def handle_update_settings(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        updates: list[tuple[str, str]] = []
        for k in DEFAULT_SETTINGS:
            if k not in data:
                continue
            val = str(data[k]).strip()
            if k in ("free_shipping_threshold", "shipping_fee"):
                try:
                    n = int(val)
                except ValueError:
                    return self.send_json({"error": f"القيمة يجب أن تكون رقماً: {k}"}, 400)
                if n < 0:
                    return self.send_json({"error": f"القيمة يجب أن تكون موجبة: {k}"}, 400)
                val = str(n)
            updates.append((k, val))

        if not updates:
            return self.send_json({"error": "لا توجد بيانات للتحديث."}, 400)

        with get_conn() as conn:
            for k, v in updates:
                conn.execute(
                    "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    (k, v),
                )
            fresh = get_settings(conn)
        self.send_json({"ok": True, "settings": fresh})

    def handle_admin_summary(self) -> None:
        with get_conn() as conn:
            summary = build_dashboard_summary(conn)
        self.send_json(summary)

    def handle_admin_auth_events(self) -> None:
        with get_conn() as conn:
            rows = conn.execute(
                """SELECT e.id, e.event_type, e.ip_address, e.user_agent, e.created_at,
                          COALESCE(u.name, '—') AS user_name
                   FROM auth_events e LEFT JOIN users u ON u.id = e.user_id
                   ORDER BY e.id DESC LIMIT 200"""
            ).fetchall()
        labels = {
            "login_success": "دخول ناجح", "login_failed": "دخول فاشل",
            "register_success": "إنشاء حساب", "register_failed": "محاولة تسجيل فاشلة",
            "logout": "تسجيل خروج", "admin_login_success": "دخول إدارة ناجح",
            "admin_login_failed": "دخول إدارة فاشل", "admin_logout": "خروج إدارة",
        }
        self.send_json({"events": [
            {"id": r["id"], "event": labels.get(r["event_type"], r["event_type"]),
             "user": r["user_name"], "ip": r["ip_address"],
             "device": r["user_agent"], "createdAt": r["created_at"]}
            for r in rows
        ]})

    def _admin_order_where(self, qs: dict) -> tuple[str, list]:
        clauses = []
        params: list = []
        search = str((qs.get("q") or [""])[0]).strip()[:100]
        if search:
            like = f"%{search}%"
            clauses.append("(CAST(id AS TEXT) LIKE ? OR customer_name LIKE ? OR phone LIKE ?)")
            params.extend([like, like, like])
        status = str((qs.get("status") or [""])[0]).strip()
        if status and status != "all":
            if status not in ALLOWED_STATUSES:
                raise ValueError("مرشح الحالة غير صالح.")
            clauses.append("status = ?")
            params.append(status)
        date_from = str((qs.get("from") or [""])[0]).strip()
        date_to = str((qs.get("to") or [""])[0]).strip()
        if date_from and date_to:
            start_utc, end_utc = cairo_date_bounds(date_from, date_to)
        elif date_from:
            start_utc, _ = cairo_date_bounds(date_from, date_from)
            end_utc = ""
        elif date_to:
            _, end_utc = cairo_date_bounds(date_to, date_to)
            start_utc = ""
        else:
            start_utc = end_utc = ""
        if start_utc:
            clauses.append("created_at >= ?")
            params.append(start_utc)
        if end_utc:
            clauses.append("created_at < ?")
            params.append(end_utc)
        return (" WHERE " + " AND ".join(clauses) if clauses else ""), params

    def handle_admin_orders(self, qs: dict) -> None:
        try:
            where, params = self._admin_order_where(qs)
            page = max(1, int((qs.get("page") or ["1"])[0]))
            page_size = min(ADMIN_PAGE_SIZE_MAX, max(1, int((qs.get("limit") or [str(ADMIN_PAGE_SIZE_DEFAULT)])[0])))
        except (ValueError, TypeError):
            return self.send_json({"error": "معايير البحث أو التصفية غير صالحة."}, 400)
        with get_conn() as conn:
            total = int(conn.execute("SELECT COUNT(*) FROM orders" + where, params).fetchone()[0])
            rows = conn.execute(
                "SELECT * FROM orders" + where + " ORDER BY id DESC LIMIT ? OFFSET ?",
                [*params, page_size, (page - 1) * page_size],
            ).fetchall()
        orders = [self._serialize_admin_order(row) for row in rows]
        self.send_json({"orders": orders, "total": total, "page": page, "pageSize": page_size,
                        "pages": (total + page_size - 1) // page_size})

    def _serialize_admin_order(self, row: sqlite3.Row) -> dict:
        try:
            items = json.loads(row["items_json"] or "[]")
        except (TypeError, json.JSONDecodeError):
            items = []
        return {
            "id": row["id"], "name": row["customer_name"], "phone": row["phone"],
            "governorate": row["governorate"], "address": row["address"], "notes": row["notes"],
            "giftMessage": row["gift_message"] if "gift_message" in row.keys() else "",
            "isGift": bool(row["is_gift"]) if "is_gift" in row.keys() else False,
            "items": items, "subtotal": row["subtotal"], "discountCode": row["discount_code"],
            "discountAmount": row["discount_amount"], "shippingFee": row["shipping_fee"],
            "total": row["total"], "status": row["status"], "createdAt": row["created_at"],
        }

    def handle_admin_orders_export(self, qs: dict) -> None:
        try:
            where, params = self._admin_order_where(qs)
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        with get_conn() as conn:
            rows = conn.execute("SELECT * FROM orders" + where + " ORDER BY id DESC", params).fetchall()
        labels = {"new": "جديد", "confirmed": "مؤكد", "shipped": "تم الشحن", "delivered": "تم التوصيل", "cancelled": "ملغي"}
        output = [["رقم الطلب", "العميل", "الموبايل", "المحافظة", "العنوان", "المنتجات", "ملاحظات", "رسالة الهدية", "الإجمالي الفرعي", "الخصم", "الشحن", "الإجمالي", "الحالة", "التاريخ"]]
        for row in rows:
            order = self._serialize_admin_order(row)
            items = " | ".join(f'{item.get("name","")} ({item.get("size","")} مل × {item.get("qty","")})' for item in order["items"] if isinstance(item, dict))
            output.append([order["id"], order["name"], order["phone"], order["governorate"], order["address"], items,
                           order["notes"], order["giftMessage"], order["subtotal"], order["discountAmount"],
                           order["shippingFee"], order["total"], labels.get(order["status"], order["status"]), order["createdAt"]])
        self.send_csv(output, "saja-orders.csv")

    def handle_admin_order_detail(self, raw_id: str) -> None:
        try:
            order_id = int(raw_id)
        except ValueError:
            return self.send_json({"error": "رقم الطلب غير صالح."}, 400)
        with get_conn() as conn:
            row = conn.execute("SELECT o.*, u.email AS customer_email FROM orders o LEFT JOIN users u ON u.id = o.user_id WHERE o.id = ?", (order_id,)).fetchone()
            if not row:
                return self.send_json({"error": "الطلب غير موجود."}, 404)
            history = conn.execute("SELECT old_status, new_status, note, created_at FROM order_status_history WHERE order_id = ? ORDER BY id DESC", (order_id,)).fetchall()
            notes = conn.execute("SELECT id, note, created_at FROM order_internal_notes WHERE order_id = ? ORDER BY id DESC", (order_id,)).fetchall()
        order = self._serialize_admin_order(row)
        order["customerEmail"] = row["customer_email"] or ""
        order["statusHistory"] = [{"oldStatus": r["old_status"], "newStatus": r["new_status"], "note": r["note"], "createdAt": r["created_at"]} for r in history]
        order["internalNotes"] = [{"id": r["id"], "note": r["note"], "createdAt": r["created_at"]} for r in notes]
        self.send_json({"order": order})

    def handle_add_order_note(self, raw_id: str) -> None:
        try:
            order_id = int(raw_id)
            data = self.read_json(max_bytes=12000)
        except (ValueError, TypeError) as exc:
            return self.send_json({"error": str(exc) or "بيانات غير صالحة."}, 400)
        note = str(data.get("note", "")).strip()
        if len(note) < 2 or len(note) > 2000:
            return self.send_json({"error": "اكتب ملاحظة من حرفين إلى 2000 حرف."}, 400)
        with get_conn() as conn:
            if not conn.execute("SELECT 1 FROM orders WHERE id = ?", (order_id,)).fetchone():
                return self.send_json({"error": "الطلب غير موجود."}, 404)
            cur = conn.execute("INSERT INTO order_internal_notes (order_id, note, created_at) VALUES (?, ?, ?)", (order_id, note, utc_now()))
            note_id = cur.lastrowid
        self.send_json({"ok": True, "id": note_id, "createdAt": utc_now()}, 201)

    def handle_admin_order_alerts(self, qs: dict) -> None:
        try:
            after_id = max(0, int((qs.get("after_id") or ["0"])[0]))
        except ValueError:
            return self.send_json({"error": "معرّف الطلب غير صالح."}, 400)
        with get_conn() as conn:
            row = conn.execute("SELECT COUNT(*) AS count, COALESCE(MAX(id), ?) AS latest FROM orders WHERE id > ?", (after_id, after_id)).fetchone()
            recent = conn.execute("SELECT id, customer_name, total, created_at FROM orders WHERE id > ? ORDER BY id DESC LIMIT 5", (after_id,)).fetchall()
        self.send_json({"count": int(row["count"]), "latestId": int(row["latest"]),
                        "orders": [{"id": r["id"], "name": r["customer_name"], "total": r["total"], "createdAt": r["created_at"]} for r in recent]})

    def handle_admin_customers(self, qs: dict) -> None:
        try:
            page = max(1, int((qs.get("page") or ["1"])[0]))
            page_size = min(100, max(1, int((qs.get("limit") or ["25"])[0])))
        except ValueError:
            return self.send_json({"error": "رقم الصفحة غير صالح."}, 400)
        search = str((qs.get("q") or [""])[0]).strip()[:100]
        where = ""
        params: list = []
        if search:
            where = " WHERE customer_name LIKE ? OR phone LIKE ?"
            params = [f"%{search}%", f"%{search}%"]
        with get_conn() as conn:
            total = int(conn.execute("SELECT COUNT(*) FROM (SELECT phone FROM orders" + where + " GROUP BY phone)", params).fetchone()[0])
            rows = conn.execute(
                "SELECT phone, MAX(customer_name) AS name, COUNT(*) AS orders_count, "
                "SUM(CASE WHEN status != 'cancelled' THEN total ELSE 0 END) AS spent, MAX(created_at) AS last_order "
                "FROM orders" + where + " GROUP BY phone ORDER BY last_order DESC LIMIT ? OFFSET ?",
                [*params, page_size, (page - 1) * page_size],
            ).fetchall()
        self.send_json({"customers": [{"phone": r["phone"], "name": r["name"], "ordersCount": int(r["orders_count"]),
                                        "totalSpent": int(r["spent"] or 0), "lastOrder": r["last_order"]} for r in rows],
                        "total": total, "page": page, "pageSize": page_size, "pages": (total + page_size - 1) // page_size})

    def handle_admin_customer_detail(self, raw_phone: str) -> None:
        phone = normalize_phone(raw_phone)
        if not phone or len(phone) > 20:
            return self.send_json({"error": "رقم الموبايل غير صالح."}, 400)
        with get_conn() as conn:
            rows = conn.execute("SELECT * FROM orders WHERE phone = ? ORDER BY id DESC", (phone,)).fetchall()
        if not rows:
            return self.send_json({"error": "لا يوجد سجل لهذا العميل."}, 404)
        orders = [self._serialize_admin_order(row) for row in rows]
        self.send_json({"customer": {"name": orders[0]["name"], "phone": phone,
                                     "ordersCount": len(orders),
                                     "totalSpent": sum(int(o["total"] or 0) for o in orders if o["status"] != "cancelled"),
                                     "orders": orders}})

    def handle_admin_reports(self, qs: dict) -> None:
        today = datetime.now(CAIRO_TZ).date()
        date_from = str((qs.get("from") or [(today - timedelta(days=29)).isoformat()])[0]).strip()
        date_to = str((qs.get("to") or [today.isoformat()])[0]).strip()
        try:
            start_utc, end_utc = cairo_date_bounds(date_from, date_to)
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        with get_conn() as conn:
            rows = conn.execute("SELECT total, status, created_at, items_json, governorate FROM orders WHERE created_at >= ? AND created_at < ? ORDER BY created_at ASC", (start_utc, end_utc)).fetchall()
        order_count = len(rows)
        cancelled = sum(1 for r in rows if r["status"] == "cancelled")
        completed_rows = [r for r in rows if r["status"] != "cancelled"]
        revenue = sum(int(r["total"] or 0) for r in completed_rows)
        daily: dict[str, dict] = {}
        products: dict[str, dict] = {}
        governorates: dict[str, dict] = {}
        for row in rows:
            day = datetime.fromisoformat(row["created_at"]).astimezone(CAIRO_TZ).date().isoformat()
            daily.setdefault(day, {"date": day, "orders": 0, "revenue": 0})
            daily[day]["orders"] += 1
            if row["status"] != "cancelled":
                daily[day]["revenue"] += int(row["total"] or 0)
                governorate = str(row["governorate"] or "غير محدد")
                gov = governorates.setdefault(governorate, {"governorate": governorate, "orders": 0, "revenue": 0})
                gov["orders"] += 1
                gov["revenue"] += int(row["total"] or 0)
                try:
                    items = json.loads(row["items_json"] or "[]")
                except (TypeError, json.JSONDecodeError):
                    items = []
                for item in items if isinstance(items, list) else []:
                    if not isinstance(item, dict):
                        continue
                    pid = str(item.get("id") or "")
                    if not pid:
                        continue
                    entry = products.setdefault(pid, {"id": pid, "name": str(item.get("name") or pid), "quantity": 0, "revenue": 0})
                    try:
                        qty = max(0, int(item.get("qty") or 0))
                        line = max(0, int(item.get("lineTotal") or (int(item.get("unitPrice") or 0) * qty)))
                    except (ValueError, TypeError):
                        continue
                    entry["quantity"] += qty
                    entry["revenue"] += line
        day_cursor = date_from
        try:
            current_day = datetime.fromisoformat(date_from).date()
            final_day = datetime.fromisoformat(date_to).date()
        except ValueError:
            return self.send_json({"error": "صيغة التاريخ غير صالحة."}, 400)
        while current_day <= final_day:
            daily.setdefault(current_day.isoformat(), {"date": current_day.isoformat(), "orders": 0, "revenue": 0})
            current_day += timedelta(days=1)
        self.send_json({"from": date_from, "to": date_to, "orders": order_count, "cancelled": cancelled,
                        "cancellationRate": round(cancelled * 100 / order_count, 1) if order_count else 0,
                        "revenue": revenue, "averageOrderValue": round(revenue / len(completed_rows)) if completed_rows else 0,
                        "daily": sorted(daily.values(), key=lambda x: x["date"]),
                        "topProducts": sorted(products.values(), key=lambda x: (x["quantity"], x["revenue"]), reverse=True)[:10],
                        "governorates": sorted(governorates.values(), key=lambda x: x["revenue"], reverse=True)})

    def handle_update_order(self, raw_id: str) -> None:
        try:
            order_id = int(raw_id)
            data = self.read_json()
        except ValueError:
            return self.send_json({"error": "بيانات الطلب غير صالحة."}, 400)

        new_status = str(data.get("status", "")).strip()
        if new_status not in ALLOWED_STATUSES:
            return self.send_json({"error": "حالة طلب غير صالحة."}, 400)

        with get_conn() as conn:
            conn.execute("BEGIN IMMEDIATE")
            try:
                row = conn.execute("SELECT status, items_json FROM orders WHERE id = ?", (order_id,)).fetchone()
                if not row:
                    conn.rollback()
                    return self.send_json({"error": "الطلب غير موجود."}, 404)
                old_status = row["status"]
                items = json.loads(row["items_json"])
                # Restore stock on cancellation; reserve it again only when available.
                if old_status != "cancelled" and new_status == "cancelled":
                    for item in items:
                        conn.execute(
                            "UPDATE products SET stock = stock + ? WHERE id = ?",
                            (int(item["qty"]), item["id"]),
                        )
                elif old_status == "cancelled" and new_status != "cancelled":
                    for item in items:
                        cur = conn.execute(
                            "UPDATE products SET stock = stock - ? WHERE id = ? AND stock >= ?",
                            (int(item["qty"]), item["id"], int(item["qty"])),
                        )
                        if cur.rowcount != 1:
                            raise ValueError("لا يمكن إعادة تفعيل الطلب: المخزون الحالي لا يكفي.")
                if new_status != old_status:
                    conn.execute("UPDATE orders SET status = ? WHERE id = ?", (new_status, order_id))
                    conn.execute("INSERT INTO order_status_history (order_id, old_status, new_status, note, created_at) VALUES (?, ?, ?, '', ?)", (order_id, old_status, new_status, utc_now()))
                conn.commit()
            except (ValueError, sqlite3.Error) as exc:
                conn.rollback()
                message = str(exc) if isinstance(exc, ValueError) else "تعذّر تحديث الطلب."
                return self.send_json({"error": message}, 409)
        self.send_json({"ok": True, "id": order_id, "status": new_status})

    def handle_admin_newsletter(self) -> None:
        with get_conn() as conn:
            rows = conn.execute("SELECT id, email, created_at FROM newsletter ORDER BY id DESC").fetchall()
        self.send_json(
            {"subscribers": [{"id": r["id"], "email": r["email"], "createdAt": r["created_at"]} for r in rows]}
        )

    def handle_admin_messages(self) -> None:
        with get_conn() as conn:
            rows = conn.execute("SELECT * FROM messages ORDER BY id DESC").fetchall()
        self.send_json({"messages": [
            {"id": r["id"], "name": r["name"], "phone": r["phone"], "email": r["email"],
             "message": r["message"], "createdAt": r["created_at"],
             "status": r["status"], "repliedAt": r["replied_at"]}
            for r in rows
        ]})

    def handle_update_message(self, raw_id: str) -> None:
        try:
            message_id = int(raw_id)
            data = self.read_json(max_bytes=4000)
        except (ValueError, TypeError):
            return self.send_json({"error": "بيانات الرسالة غير صالحة."}, 400)
        status = str(data.get("status", "")).strip()
        if status not in {"read", "replied"}:
            return self.send_json({"error": "حالة الرسالة غير صالحة."}, 400)
        with get_conn() as conn:
            cur = conn.execute("UPDATE messages SET status = ?, replied_at = CASE WHEN ? = 'replied' THEN ? ELSE replied_at END WHERE id = ?",
                               (status, status, utc_now(), message_id))
            if not cur.rowcount:
                return self.send_json({"error": "الرسالة غير موجودة."}, 404)
        self.send_json({"ok": True, "status": status})

    def handle_delete_message(self, raw_id: str) -> None:
        try:
            message_id = int(raw_id)
        except ValueError:
            return self.send_json({"error": "معرّف الرسالة غير صالح."}, 400)
        with get_conn() as conn:
            cur = conn.execute("DELETE FROM messages WHERE id = ?", (message_id,))
            if not cur.rowcount:
                return self.send_json({"error": "الرسالة غير موجودة."}, 404)
        self.send_json({"ok": True})

    def handle_admin_reviews(self) -> None:
        with get_conn() as conn:
            rows = conn.execute(
                """
                SELECT r.id, r.product_id, COALESCE(p.name, r.product_id) AS product_name,
                       r.author, r.rating, r.comment, r.created_at
                FROM reviews r
                LEFT JOIN products p ON p.id = r.product_id
                ORDER BY r.id DESC
                """
            ).fetchall()
        self.send_json(
            {
                "reviews": [
                    {
                        "id": r["id"],
                        "productId": r["product_id"],
                        "productName": r["product_name"],
                        "author": r["author"],
                        "rating": r["rating"],
                        "comment": r["comment"],
                        "createdAt": r["created_at"],
                    }
                    for r in rows
                ]
            }
        )

    def handle_delete_review(self, raw_id: str) -> None:
        try:
            rid = int(raw_id)
        except ValueError:
            return self.send_json({"error": "معرّف غير صالح."}, 400)
        with get_conn() as conn:
            cur = conn.execute("DELETE FROM reviews WHERE id = ?", (rid,))
            if cur.rowcount == 0:
                return self.send_json({"error": "التقييم غير موجود."}, 404)
        self.send_json({"ok": True})

    def handle_admin_coupons(self) -> None:
        with get_conn() as conn:
            rows = conn.execute("""
                SELECT c.code, c.percent, c.active, c.created_at, c.expires_at, c.usage_limit,
                       (SELECT COUNT(*) FROM orders o WHERE o.discount_code = c.code AND o.status != 'cancelled') AS used_count
                FROM coupons c ORDER BY c.created_at DESC
            """).fetchall()
        self.send_json({"coupons": [
            {"code": r["code"], "percent": r["percent"], "active": bool(r["active"]),
             "createdAt": r["created_at"], "expiresAt": r["expires_at"],
             "usageLimit": int(r["usage_limit"] or 0), "usedCount": int(r["used_count"] or 0)}
            for r in rows
        ]})

    def handle_create_coupon(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        code = str(data.get("code", "")).strip().upper()
        try:
            percent = int(data.get("percent", 0))
            usage_limit = max(0, int(data.get("usageLimit", 0) or 0))
        except (TypeError, ValueError):
            return self.send_json({"error": "نسبة الخصم وحد الاستخدام يجب أن تكونا أرقاماً."}, 400)
        expires_at = str(data.get("expiresAt", "")).strip()
        if expires_at:
            try:
                datetime.fromisoformat(expires_at)
            except ValueError:
                return self.send_json({"error": "تاريخ الانتهاء غير صالح."}, 400)
        if not COUPON_RE.match(code) or percent < 1 or percent > 90 or usage_limit > 1_000_000:
            return self.send_json({"error": "الكود يجب أن يكون حروف/أرقام إنجليزية (3-20) والنسبة 1-90 وحد الاستخدام لا يتجاوز مليوناً."}, 400)
        with get_conn() as conn:
            conn.execute("""
                INSERT INTO coupons (code, percent, active, created_at, expires_at, usage_limit)
                VALUES (?, ?, 1, ?, ?, ?)
                ON CONFLICT(code) DO UPDATE SET percent=excluded.percent, active=1,
                    expires_at=excluded.expires_at, usage_limit=excluded.usage_limit
            """, (code, percent, utc_now(), expires_at, usage_limit))
        self.send_json({"ok": True, "code": code, "percent": percent}, 201)

    def handle_update_coupon(self, raw_code: str) -> None:
        code = raw_code.strip().upper()
        try:
            data = self.read_json(max_bytes=4000)
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)
        updates = []
        params: list = []
        if "active" in data:
            updates.append("active = ?")
            params.append(1 if data["active"] else 0)
        if "percent" in data:
            try:
                percent = int(data["percent"])
            except (TypeError, ValueError):
                return self.send_json({"error": "نسبة الخصم غير صالحة."}, 400)
            if not 1 <= percent <= 90:
                return self.send_json({"error": "نسبة الخصم يجب أن تكون بين 1 و90."}, 400)
            updates.append("percent = ?")
            params.append(percent)
        if "usageLimit" in data:
            try:
                limit = int(data["usageLimit"])
            except (TypeError, ValueError):
                return self.send_json({"error": "حد الاستخدام غير صالح."}, 400)
            if not 0 <= limit <= 1_000_000:
                return self.send_json({"error": "حد الاستخدام يجب أن يكون بين صفر ومليون."}, 400)
            updates.append("usage_limit = ?")
            params.append(limit)
        if "expiresAt" in data:
            expires = str(data["expiresAt"] or "").strip()
            if expires:
                try:
                    datetime.fromisoformat(expires)
                except ValueError:
                    return self.send_json({"error": "تاريخ الانتهاء غير صالح."}, 400)
            updates.append("expires_at = ?")
            params.append(expires)
        if not updates:
            return self.send_json({"error": "لا توجد بيانات للتحديث."}, 400)
        params.append(code)
        with get_conn() as conn:
            cur = conn.execute("UPDATE coupons SET " + ", ".join(updates) + " WHERE code = ?", params)
            if not cur.rowcount:
                return self.send_json({"error": "الكود غير موجود."}, 404)
        self.send_json({"ok": True})

    def handle_delete_coupon(self, code: str) -> None:
        with get_conn() as conn:
            cur = conn.execute("DELETE FROM coupons WHERE code = ?", (code.upper(),))
            if cur.rowcount == 0:
                return self.send_json({"error": "الكود غير موجود."}, 404)
        self.send_json({"ok": True})

    def handle_delete_newsletter(self, raw_id: str) -> None:
        try:
            subscriber_id = int(raw_id)
        except ValueError:
            return self.send_json({"error": "معرّف المشترك غير صالح."}, 400)
        with get_conn() as conn:
            cur = conn.execute("DELETE FROM newsletter WHERE id = ?", (subscriber_id,))
            if not cur.rowcount:
                return self.send_json({"error": "المشترك غير موجود."}, 404)
        self.send_json({"ok": True})

    def handle_upload_image(self) -> None:
        try:
            data = self.read_json(max_bytes=8_000_000)
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        data_url = str(data.get("dataUrl", ""))
        m = re.match(r"^data:image/(jpeg|jpg|png|webp);base64,(.+)$", data_url, re.DOTALL)
        if not m:
            return self.send_json({"error": "ارفع صورة بصيغة JPG أو PNG أو WebP فقط."}, 400)

        declared_ext = "jpg" if m.group(1) in ("jpeg", "jpg") else m.group(1)
        try:
            raw_bytes = base64.b64decode(m.group(2), validate=True)
        except Exception:
            return self.send_json({"error": "بيانات الصورة تالفة."}, 400)

        if len(raw_bytes) == 0 or len(raw_bytes) > 5 * 1024 * 1024:
            return self.send_json({"error": "الحد الأقصى لحجم الصورة 5 ميجابايت."}, 400)

        ext = detect_image_extension(raw_bytes)
        if ext is None or ext != declared_ext:
            return self.send_json({"error": "محتوى الملف لا يطابق صيغة الصورة المعلنة."}, 400)

        images_dir = BASE_DIR / "images"
        images_dir.mkdir(exist_ok=True)
        filename = f"prod-{secrets.token_hex(6)}.{ext}"
        (images_dir / filename).write_bytes(raw_bytes)
        self.send_json({"path": f"images/{filename}"}, 201)

    def handle_admin_products(self, qs: dict) -> None:
        search = str((qs.get("q") or [""])[0]).strip()[:100]
        include_archived = str((qs.get("archived") or ["0"])[0]) == "1"
        clauses = []
        params: list = []
        if not include_archived:
            clauses.append("archived = 0")
        if search:
            clauses.append("(name LIKE ? OR category LIKE ? OR family LIKE ? OR id LIKE ?)")
            params.extend([f"%{search}%"] * 4)
        where = " WHERE " + " AND ".join(clauses) if clauses else ""
        with get_conn() as conn:
            rows = conn.execute("SELECT * FROM products" + where + " ORDER BY archived ASC, featured DESC, created_at ASC", params).fetchall()
        products = []
        for row in rows:
            product = row_to_product(row)
            product["archived"] = bool(row["archived"])
            products.append(product)
        self.send_json({"products": products})

    def handle_create_product(self) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        pid = re.sub(r"[^a-z0-9-]+", "-", str(data.get("id", "")).strip().lower()).strip("-")
        name = str(data.get("name", "")).strip()
        category = str(data.get("category", "oud")).strip()
        family = str(data.get("family", "عود وشرقي")).strip()
        badge = str(data.get("badge", "")).strip()
        image = str(data.get("image", "images/hero-oud.jpg")).strip()
        short_notes = str(data.get("shortNotes", "")).strip()
        description = str(data.get("description", "")).strip()
        story = str(data.get("story", "")).strip()
        top_notes = str(data.get("topNotes", "")).strip()
        heart_notes = str(data.get("heartNotes", "")).strip()
        base_notes = str(data.get("baseNotes", "")).strip()
        try:
            price_50 = int(data.get("price50", 0))
            price_100 = int(data.get("price100", 0))
            stock = int(data.get("stock", 20))
        except (TypeError, ValueError):
            return self.send_json({"error": "الأسعار والمخزون يجب أن تكون أرقاماً."}, 400)

        if not pid or not name or price_50 <= 0 or price_100 <= 0:
            return self.send_json({"error": "أدخل المعرّف والاسم والسعرين بشكل صحيح."}, 400)

        with get_conn() as conn:
            if conn.execute("SELECT 1 FROM products WHERE id = ?", (pid,)).fetchone():
                return self.send_json({"error": "يوجد عطر بنفس المعرّف بالفعل."}, 409)
            conn.execute(
                """
                INSERT INTO products (
                    id, name, category, family, badge, image, short_notes,
                    description, story, top_notes, heart_notes, base_notes,
                    longevity, sillage, price_50, price_100, stock, featured, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 85, 75, ?, ?, ?, 0, ?)
                """,
                (
                    pid, name, category, family, badge, image, short_notes,
                    description, story, top_notes, heart_notes, base_notes,
                    price_50, price_100, stock, utc_now(),
                ),
            )
            row = conn.execute("SELECT * FROM products WHERE id = ?", (pid,)).fetchone()
        self.send_json({"product": row_to_product(row)}, 201)

    def handle_update_product(self, product_id: str) -> None:
        try:
            data = self.read_json()
        except ValueError as exc:
            return self.send_json({"error": str(exc)}, 400)

        updates = []
        params: list = []
        for key, col in (
            ("price50", "price_50"),
            ("price100", "price_100"),
            ("stock", "stock"),
            ("longevity", "longevity"),
            ("sillage", "sillage"),
        ):
            if key in data:
                try:
                    val = int(data[key])
                except (TypeError, ValueError):
                    return self.send_json({"error": f"قيمة غير صالحة لـ {key}."}, 400)
                if val < 0:
                    return self.send_json({"error": f"قيمة غير صالحة لـ {key}."}, 400)
                updates.append(f"{col} = ?")
                params.append(val)

        for key, col in (
            ("name", "name"),
            ("category", "category"),
            ("family", "family"),
            ("badge", "badge"),
            ("image", "image"),
            ("shortNotes", "short_notes"),
            ("description", "description"),
            ("story", "story"),
            ("topNotes", "top_notes"),
            ("heartNotes", "heart_notes"),
            ("baseNotes", "base_notes"),
        ):
            if key in data:
                updates.append(f"{col} = ?")
                params.append(str(data[key]).strip())

        if "featured" in data:
            updates.append("featured = ?")
            params.append(1 if data["featured"] else 0)

        if "archived" in data:
            updates.append("archived = ?")
            params.append(1 if data["archived"] else 0)

        if not updates:
            return self.send_json({"error": "لا توجد بيانات للتحديث."}, 400)

        params.append(product_id)
        with get_conn() as conn:
            cur = conn.execute(f"UPDATE products SET {', '.join(updates)} WHERE id = ?", params)
            if cur.rowcount == 0:
                return self.send_json({"error": "العطر غير موجود."}, 404)
            row = conn.execute("SELECT * FROM products WHERE id = ?", (product_id,)).fetchone()
        self.send_json({"product": row_to_product(row)})

    def handle_delete_product(self, product_id: str) -> None:
        # Keep historical order references intact; the legacy DELETE route now archives only.
        with get_conn() as conn:
            cur = conn.execute("UPDATE products SET archived = 1 WHERE id = ?", (product_id,))
            if cur.rowcount == 0:
                return self.send_json({"error": "العطر غير موجود."}, 404)
        self.send_json({"ok": True, "archived": True})

    # ---------------- Static files ----------------
    def serve_static(self, req_path: str) -> None:
        rel = "index.html" if req_path in ("/", "") else req_path.lstrip("/")
        if rel.startswith(".") or "/." in rel:
            return self.send_error(HTTPStatus.FORBIDDEN)
        target = (BASE_DIR / rel).resolve()
        try:
            target.relative_to(BASE_DIR)
        except ValueError:
            return self.send_error(HTTPStatus.FORBIDDEN)

        if target.suffix.lower() in {".py", ".db", ".sqlite", ".zip", ".json", ".md"}:
            return self.send_error(HTTPStatus.FORBIDDEN)
        if not target.is_file():
            return self.send_error(HTTPStatus.NOT_FOUND)

        mime, _ = mimetypes.guess_type(str(target))
        data = target.read_bytes()
        if rel == "product.html":
            product_id = (parse_qs(urlparse(self.path).query).get("id") or ["saja-oud"])[0].strip()
            if re.fullmatch(r"[a-z0-9-]{1,80}", product_id):
                with get_conn() as conn:
                    product_row = conn.execute("SELECT * FROM products WHERE id = ? AND archived = 0", (product_id,)).fetchone()
                if product_row:
                    rendered = render_product_seo(data.decode("utf-8"), row_to_product(product_row), product_id)
                    data = rendered.encode("utf-8")
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", f"{mime or 'application/octet-stream'}")
        self.send_header("Content-Length", str(len(data)))
        if mime and (mime.startswith("text/") or mime in {"application/javascript", "application/json"}):
            self.send_header("Cache-Control", "no-cache, must-revalidate")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("X-Frame-Options", "DENY")
        self.send_header("Referrer-Policy", "strict-origin-when-cross-origin")
        self.send_header("Permissions-Policy", "camera=(), microphone=(), geolocation=()")
        self.end_headers()
        self.wfile.write(data)


def main() -> None:
    if not ADMIN_PASSWORD:
        raise RuntimeError("Set SAJA_ADMIN_PASS to a strong, unique password before starting the server.")
    if len(ADMIN_PASSWORD) < 16:
        raise RuntimeError("SAJA_ADMIN_PASS must contain at least 16 characters.")
    init_db()
    server = ThreadingHTTPServer((HOST, PORT), SajaHandler)
    print(f"Saja Perfumes server running at http://{HOST}:{PORT}")
    print(f"Admin dashboard: http://localhost:{PORT}/admin.html")
    print("Default coupon: SAJA10 (10% off)")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nShutting down...")
        server.server_close()


if __name__ == "__main__":
    main()
