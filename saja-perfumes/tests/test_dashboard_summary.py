import json
import sqlite3
import unittest
from datetime import datetime, timezone

from server import build_dashboard_summary


class DashboardSummaryTests(unittest.TestCase):
    def setUp(self):
        self.conn = sqlite3.connect(":memory:")
        self.conn.row_factory = sqlite3.Row
        self.conn.executescript(
            """
            CREATE TABLE orders (
                id INTEGER PRIMARY KEY,
                customer_name TEXT NOT NULL,
                total INTEGER NOT NULL,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL,
                items_json TEXT NOT NULL
            );
            CREATE TABLE products (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                stock INTEGER NOT NULL
            );
            CREATE TABLE messages (id INTEGER PRIMARY KEY);
            CREATE TABLE newsletter (id INTEGER PRIMARY KEY);
            """
        )
        for index in range(9):
            self.conn.execute(
                "INSERT INTO products (id, name, stock) VALUES (?, ?, ?)",
                (f"p{index}", f"عطر {index}", index % 5),
            )
        self.conn.execute("INSERT INTO messages DEFAULT VALUES")
        self.conn.execute("INSERT INTO newsletter DEFAULT VALUES")
        self.now = datetime(2026, 12, 26, 12, 0, tzinfo=timezone.utc)

    def tearDown(self):
        self.conn.close()

    def add_order(self, order_id, day, total, status, items, name="عميل"):
        self.conn.execute(
            """
            INSERT INTO orders (id, customer_name, total, status, created_at, items_json)
            VALUES (?, ?, ?, ?, ?, ?)
            """,
            (
                order_id,
                name,
                total,
                status,
                f"{day}T10:00:00+00:00",
                json.dumps(items, ensure_ascii=False),
            ),
        )

    def test_builds_weekly_sales_and_compares_previous_week(self):
        self.add_order(1, "2026-12-26", 200, "new", [
            {"id": "p1", "name": "العود", "qty": 2, "unitPrice": 100, "lineTotal": 200}
        ])
        self.add_order(2, "2026-12-22", 100, "delivered", [
            {"id": "p1", "name": "العود", "qty": 1, "unitPrice": 100, "lineTotal": 100}
        ])
        self.add_order(3, "2026-12-19", 100, "delivered", [
            {"id": "p2", "name": "ورد", "qty": 1, "unitPrice": 100, "lineTotal": 100}
        ])
        self.add_order(4, "2026-12-25", 500, "cancelled", [
            {"id": "p3", "name": "ملغي", "qty": 5, "unitPrice": 100, "lineTotal": 500}
        ])

        result = build_dashboard_summary(self.conn, self.now)

        self.assertEqual(result["weeklyRevenue"], 300)
        self.assertEqual(result["previousWeekRevenue"], 100)
        self.assertEqual(result["revenueChangePercent"], 200.0)
        self.assertEqual(result["weeklyOrders"], 2)
        self.assertEqual(result["weeklyAverageOrderValue"], 150)
        self.assertEqual(len(result["dailySales"]), 7)
        self.assertEqual(len(result["previousDailySales"]), 7)
        self.assertEqual(result["topProducts"][0]["id"], "p1")
        self.assertEqual(result["topProducts"][0]["quantity"], 3)
        self.assertEqual(result["ordersCount"], 4)
        self.assertEqual(result["activeOrdersCount"], 3)
        self.assertEqual(result["pendingOrdersCount"], 1)

    def test_counts_all_low_stock_products_but_limits_the_attention_list(self):
        result = build_dashboard_summary(self.conn, self.now)
        self.assertEqual(result["lowStockCount"], 9)
        self.assertEqual(len(result["lowStockProducts"]), 8)
        self.assertEqual(result["lowStockThreshold"], 5)

    def test_empty_store_returns_zero_values_and_complete_date_windows(self):
        result = build_dashboard_summary(self.conn, self.now)
        self.assertEqual(result["weeklyRevenue"], 0)
        self.assertEqual(result["weeklyOrders"], 0)
        self.assertIsNone(result["revenueChangePercent"])
        self.assertEqual(result["weeklyAverageOrderValue"], 0)
        self.assertEqual(len(result["dailySales"]), 7)
        self.assertEqual(len(result["previousDailySales"]), 7)
        self.assertEqual(result["topProducts"], [])
        self.assertEqual(result["recentOrders"], [])
        self.assertEqual(result["messagesCount"], 1)
        self.assertEqual(result["newsletterCount"], 1)


if __name__ == "__main__":
    unittest.main()
