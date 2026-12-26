import json
import sqlite3
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import server


class AdminApiLogicTests(unittest.TestCase):
    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.db_path = Path(self.temp_dir.name) / "admin-api-fakes.db"
        self.db_patch = patch.object(server, "DB_PATH", self.db_path)
        self.db_patch.start()
        server.init_db()
        with server.get_conn() as conn:
            self.insert_order(conn, 101, "عميل أول", "01011111111", "الجيزة", "new",
                              "2026-12-26T22:30:00+00:00", 100,
                              [{"id": "oud", "name": "عود تجريبي", "qty": 2, "unitPrice": 50, "lineTotal": 100}])
            self.insert_order(conn, 102, "عميل ثان", "01011111111", "القاهرة", "delivered",
                              "2026-12-27T10:00:00+00:00", 200,
                              [{"id": "musk", "name": "مسك تجريبي", "qty": 1, "unitPrice": 200, "lineTotal": 200}])
            self.insert_order(conn, 103, "عميل ثالث", "01022222222", "الجيزة", "cancelled",
                              "2026-12-27T23:00:00+00:00", 150, [])

    def tearDown(self):
        self.db_patch.stop()
        self.temp_dir.cleanup()

    @staticmethod
    def insert_order(conn, order_id, name, phone, governorate, status, created_at, total, items):
        conn.execute(
            """INSERT INTO orders (
                id, customer_name, phone, governorate, address, notes, gift_message, is_gift,
                items_json, subtotal, discount_code, discount_amount, shipping_fee, total,
                status, created_at, user_id
            ) VALUES (?, ?, ?, ?, ?, '', '', 0, ?, ?, '', 0, 0, ?, ?, ?, NULL)""",
            (order_id, name, phone, governorate, "عنوان اختباري", json.dumps(items, ensure_ascii=False),
             total, total, status, created_at),
        )
        conn.execute(
            "INSERT INTO order_status_history (order_id, old_status, new_status, note, created_at) VALUES (?, '', ?, '', ?)",
            (order_id, status, created_at),
        )

    def handler(self):
        instance = server.SajaHandler.__new__(server.SajaHandler)
        captured = {}
        instance.send_json = lambda payload, status=200, extra_headers=None: captured.update(payload=payload, status=status)
        return instance, captured

    def test_orders_are_filtered_and_paginated_server_side(self):
        handler, captured = self.handler()
        handler.handle_admin_orders({"q": ["01011111111"], "status": ["all"], "page": ["1"], "limit": ["1"]})
        self.assertEqual(captured["status"], 200)
        self.assertEqual(captured["payload"]["total"], 2)
        self.assertEqual(len(captured["payload"]["orders"]), 1)
        self.assertEqual(captured["payload"]["orders"][0]["id"], 102)
        handler, captured = self.handler()
        handler.handle_admin_orders({"q": ["01011111111"], "status": ["new"], "page": ["1"], "limit": ["25"]})
        self.assertEqual(captured["payload"]["total"], 1)
        self.assertEqual(captured["payload"]["orders"][0]["id"], 101)

    def test_order_date_filter_uses_cairo_calendar_day(self):
        handler, captured = self.handler()
        handler.handle_admin_orders({"from": ["2026-12-27"], "to": ["2026-12-27"], "page": ["1"], "limit": ["25"]})
        ids = [order["id"] for order in captured["payload"]["orders"]]
        self.assertEqual(ids, [102, 101])

    def test_report_aggregates_only_the_selected_cairo_day(self):
        handler, captured = self.handler()
        handler.handle_admin_reports({"from": ["2026-12-27"], "to": ["2026-12-27"]})
        report = captured["payload"]
        self.assertEqual(report["orders"], 2)
        self.assertEqual(report["cancelled"], 0)
        self.assertEqual(report["revenue"], 300)
        self.assertEqual(report["averageOrderValue"], 150)
        self.assertEqual(len(report["daily"]), 1)
        self.assertEqual(report["daily"][0]["date"], "2026-12-27")
        self.assertEqual({row["governorate"] for row in report["governorates"]}, {"الجيزة", "القاهرة"})

    def test_order_detail_includes_status_history_and_internal_notes(self):
        with server.get_conn() as conn:
            conn.execute("INSERT INTO order_internal_notes (order_id, note, created_at) VALUES (101, 'ملاحظة اختبارية', '2026-12-27T00:00:00+00:00')")
        handler, captured = self.handler()
        handler.handle_admin_order_detail("101")
        order = captured["payload"]["order"]
        self.assertEqual(order["id"], 101)
        self.assertEqual(order["statusHistory"][0]["newStatus"], "new")
        self.assertEqual(order["internalNotes"][0]["note"], "ملاحظة اختبارية")

    def test_pagination_handles_hundreds_of_fake_orders(self):
        with server.get_conn() as conn:
            for order_id in range(200, 450):
                self.insert_order(conn, order_id, "عميل تجريبي " + str(order_id), "01033333333",
                                  "الجيزة", "new", "2026-12-27T12:00:00+00:00", 100, [])
        handler, captured = self.handler()
        handler.handle_admin_orders({"page": ["11"], "limit": ["25"]})
        payload = captured["payload"]
        self.assertEqual(payload["total"], 253)
        self.assertEqual(payload["pages"], 11)
        self.assertEqual(len(payload["orders"]), 3)

    def test_empty_order_list_is_returned_as_empty_not_as_an_error(self):
        with server.get_conn() as conn:
            conn.execute("DELETE FROM orders")
        handler, captured = self.handler()
        handler.handle_admin_orders({"page": ["1"], "limit": ["25"]})
        self.assertEqual(captured["status"], 200)
        self.assertEqual(captured["payload"]["total"], 0)
        self.assertEqual(captured["payload"]["orders"], [])

    def test_long_customer_name_is_preserved_in_order_detail_data(self):
        long_name = "اسم عميل طويل " + ("سَجَى " * 60)
        with server.get_conn() as conn:
            conn.execute("UPDATE orders SET customer_name = ? WHERE id = 101", (long_name,))
        handler, captured = self.handler()
        handler.handle_admin_order_detail("101")
        self.assertEqual(captured["payload"]["order"]["name"], long_name)


if __name__ == "__main__":
    unittest.main()
