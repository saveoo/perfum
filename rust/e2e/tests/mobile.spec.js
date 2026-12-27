const { test, expect } = require("@playwright/test");

test("mobile catalog filtering and cart interaction", async ({ page }) => {
  await page.goto("/shop.html");
  await expect(page.locator("#shop-grid .product-card")).toHaveCount(1);
  await page.locator('[data-filter="oud"]').click();
  await page.locator('[data-add="test-oud"]').click();
  await expect(page.locator("#cart-count")).toHaveText("1");
  await page.locator("#cart-open-btn").click();
  await expect(page.locator("#cart-drawer")).toBeVisible();
});
