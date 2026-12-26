import unittest
from pathlib import Path


class AdminLayoutContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.html = (Path(__file__).resolve().parent.parent / "admin.html").read_text(encoding="utf-8")

    def test_responsive_breakpoints_cover_requested_viewports(self):
        for breakpoint in ("max-width:520px", "max-width:760px", "max-width:900px", "max-width:1100px"):
            with self.subTest(breakpoint=breakpoint):
                self.assertIn(breakpoint, self.html)

    def test_mobile_order_and_product_cards_and_long_content_wrapping_exist(self):
        self.assertIn(".order-cards", self.html)
        self.assertIn(".product-cards", self.html)
        self.assertIn("overflow-wrap:anywhere", self.html)
        self.assertIn(".admin-sidebar.is-open", self.html)

    def test_dialog_keyboard_and_table_accessibility_contracts_exist(self):
        self.assertIn("function openAccessibleDialog", self.html)
        self.assertIn('event.key === "Escape"', self.html)
        self.assertIn('scope="col"', self.html)
        self.assertIn('aria-live="polite"', self.html)


if __name__ == "__main__":
    unittest.main()
