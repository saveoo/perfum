import json
import sqlite3
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import server


class AdminMigrationTests(unittest.TestCase):
    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.db_path = Path(self.temp_dir.name) / "legacy-saja.db"
        with sqlite3.connect(self.db_path) as conn:
            conn.executescript(
                """
                CREATE TABLE products (
                    id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL,
                    family TEXT NOT NULL, badge TEXT NOT NULL DEFAULT '', image TEXT NOT NULL,
                    short_notes TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '',
                    story TEXT NOT NULL DEFAULT '', top_notes TEXT NOT NULL DEFAULT '',
                    heart_notes TEXT NOT NULL DEFAULT '', base_notes TEXT NOT NULL DEFAULT '',
                    longevity INTEGER NOT NULL DEFAULT 80, sillage INTEGER NOT NULL DEFAULT 70,
                    price_50 INTEGER NOT NULL, price_100 INTEGER NOT NULL,
                    stock INTEGER NOT NULL DEFAULT 20, featured INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );
                CREATE TABLE users (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
                    email TEXT NOT NULL UNIQUE COLLATE NOCASE, password_hash TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );
                CREATE TABLE customer_sessions (
                    token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL,
                    created_at TEXT NOT NULL, expires_at TEXT NOT NULL
                );
                CREATE TABLE auth_events (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, user_id INTEGER,
                    event_type TEXT NOT NULL, ip_address TEXT NOT NULL DEFAULT 'unknown',
                    user_agent TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
                );
                CREATE TABLE orders (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, customer_name TEXT NOT NULL,
                    phone TEXT NOT NULL, governorate TEXT NOT NULL, address TEXT NOT NULL,
                    notes TEXT NOT NULL DEFAULT '', items_json TEXT NOT NULL,
                    subtotal INTEGER NOT NULL, discount_code TEXT NOT NULL DEFAULT '',
                    discount_amount INTEGER NOT NULL DEFAULT 0, shipping_fee INTEGER NOT NULL,
                    total INTEGER NOT NULL, status TEXT NOT NULL DEFAULT 'new',
                    created_at TEXT NOT NULL, user_id INTEGER
                );
                CREATE TABLE coupons (
                    code TEXT PRIMARY KEY, percent INTEGER NOT NULL,
                    active INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL
                );
                CREATE TABLE reviews (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, product_id TEXT NOT NULL,
                    author TEXT NOT NULL, rating INTEGER NOT NULL, comment TEXT NOT NULL,
                    created_at TEXT NOT NULL, user_id INTEGER, order_id INTEGER
                );
                CREATE TABLE messages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
                    phone TEXT NOT NULL DEFAULT '', email TEXT NOT NULL DEFAULT '',
                    message TEXT NOT NULL, created_at TEXT NOT NULL
                );
                CREATE TABLE newsletter (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, email TEXT NOT NULL UNIQUE,
                    created_at TEXT NOT NULL
                );
                CREATE TABLE admin_sessions (
                    token TEXT PRIMARY KEY, created_at TEXT NOT NULL,
                    expires_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                INSERT INTO orders (
                    id, customer_name, phone, governorate, address, notes, items_json,
                    subtotal, discount_code, discount_amount, shipping_fee, total,
                    status, created_at
                ) VALUES (
                    41, 'عميل تجريبي', '01000000000', 'الجيزة', 'عنوان اختباري',
                    'موعد مناسب | [تغليف هدية] ألف مبروك | من العائلة', '[]',
                    500, 'OLD10', 50, 60, 510, 'shipped', '2026-12-26T12:00:00+00:00'
                );
                INSERT INTO coupons (code, percent, active, created_at)
                VALUES ('OLD10', 10, 1, '2026-12-01T00:00:00+00:00');
                INSERT INTO messages (name, phone, email, message, created_at)
                VALUES ('رسالة اختبار', '', '', 'رسالة تجريبية', '2026-12-26T12:00:00+00:00');
                """
            )
        self.patch = patch.object(server, "DB_PATH", self.db_path)
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        self.temp_dir.cleanup()

    def test_legacy_order_and_coupon_survive_migration(self):
        server.init_db()
        with server.get_conn() as conn:
            order = conn.execute("SELECT * FROM orders WHERE id = 41").fetchone()
            coupon = conn.execute("SELECT * FROM coupons WHERE code = 'OLD10'").fetchone()
            message = conn.execute("SELECT * FROM messages WHERE id = 1").fetchone()
            history = conn.execute("SELECT * FROM order_status_history WHERE order_id = 41").fetchall()
        self.assertIsNotNone(order)
        self.assertEqual(order["customer_name"], "عميل تجريبي")
        self.assertEqual(order["notes"], "موعد مناسب")
        self.assertEqual(order["gift_message"], "ألف مبروك | من العائلة")
        self.assertEqual(order["is_gift"], 1)
        self.assertEqual(order["status"], "shipped")
        self.assertEqual(coupon["percent"], 10)
        self.assertEqual(coupon["expires_at"], "")
        self.assertEqual(coupon["usage_limit"], 0)
        self.assertEqual(message["status"], "new")
        self.assertEqual(len(history), 1)
        self.assertEqual(history[0]["new_status"], "shipped")

    def test_migration_is_idempotent(self):
        server.init_db()
        server.init_db()
        with server.get_conn() as conn:
            self.assertEqual(conn.execute("SELECT COUNT(*) FROM orders WHERE id = 41").fetchone()[0], 1)
            self.assertEqual(conn.execute("SELECT COUNT(*) FROM order_status_history WHERE order_id = 41").fetchone()[0], 1)

    def test_product_archive_column_preserves_catalog_rows(self):
        server.init_db()
        with server.get_conn() as conn:
            product = conn.execute("SELECT id, archived FROM products WHERE id = 'saja-oud'").fetchone()
            self.assertIsNotNone(product)
            self.assertEqual(product["archived"], 0)
            conn.execute("UPDATE products SET archived = 1 WHERE id = ?", (product["id"],))
            archived = conn.execute("SELECT id, archived FROM products WHERE id = ?", (product["id"],)).fetchone()
        self.assertEqual(archived["id"], "saja-oud")
        self.assertEqual(archived["archived"], 1)


class CouponEligibilityTests(unittest.TestCase):
    def test_coupon_requires_active_unexpired_and_remaining_uses(self):
        base = {"active": 1, "expires_at": "2026-12-31", "usage_limit": 3}
        self.assertTrue(server.coupon_is_usable(base, 2, "2026-12-27"))
        self.assertFalse(server.coupon_is_usable(base, 3, "2026-12-27"))
        self.assertFalse(server.coupon_is_usable(base, 0, "2027-01-01"))
        paused = {**base, "active": 0}
        self.assertFalse(server.coupon_is_usable(paused, 0, "2026-12-27"))

    def test_zero_usage_limit_means_unlimited(self):
        coupon = {"active": 1, "expires_at": "", "usage_limit": 0}
        self.assertTrue(server.coupon_is_usable(coupon, 999999, "2026-12-27"))

    def test_coupon_eligibility_accepts_sqlite_rows(self):
        conn = sqlite3.connect(":memory:")
        conn.row_factory = sqlite3.Row
        conn.execute("CREATE TABLE coupons (code TEXT, percent INTEGER, active INTEGER, expires_at TEXT, usage_limit INTEGER)")
        conn.execute("INSERT INTO coupons VALUES ('TEST10', 10, 1, '2026-12-31', 4)")
        row = conn.execute("SELECT code, percent, active, expires_at, usage_limit FROM coupons").fetchone()
        self.assertTrue(server.coupon_is_usable(row, 3, "2026-12-27"))
        conn.close()


class CairoDateRangeTests(unittest.TestCase):
    def test_inclusive_cairo_day_maps_to_utc_half_open_interval(self):
        start, end = server.cairo_date_bounds("2026-12-27", "2026-12-27")
        self.assertEqual(start, "2026-12-26T22:00:00+00:00")
        self.assertEqual(end, "2026-12-27T22:00:00+00:00")

    def test_rejects_reversed_or_invalid_ranges(self):
        with self.assertRaises(ValueError):
            server.cairo_date_bounds("2026-12-28", "2026-12-27")
        with self.assertRaises(ValueError):
            server.cairo_date_bounds("not-a-date", "2026-12-27")


if __name__ == "__main__":
    unittest.main()
