const { test, expect } = require("@playwright/test");

test("storefront and checkout use the synthetic Rust backend", async ({ page }) => {
  await page.goto("/index.html");
  await expect(page.locator("body")).toContainText("سَجَى");

  await page.goto("/shop.html");
  await expect(page.locator("#shop-grid .product-card")).toHaveCount(1);
  await expect(page.locator("#shop-grid")).toContainText("عود الاختبار");

  await page.locator('[data-filter="oud"]').click();
  await page.locator("#shop-search").fill("زعفران");
  await expect(page.locator("#shop-grid .product-card")).toHaveCount(1);
  await page.locator("#shop-search").fill("لا يوجد منتج");
  await expect(page.locator("#shop-grid .product-card")).toHaveCount(0);
  await page.locator("#shop-search").fill("");

  await page.locator('[data-add="test-oud"]').click();
  await expect(page.locator("#cart-count")).toHaveText("1");
  await page.locator("#cart-open-btn").click();
  await expect(page.locator("#cart-drawer")).toBeVisible();

  await page.goto("/product.html?id=test-oud");
  await expect(page).toHaveTitle(/عود الاختبار/);

  const coupon = await page.request.post("/api/coupons/validate", {
    data: { code: "TEST10", subtotal: 780 }
  });
  expect(coupon.ok()).toBeTruthy();

  const orderInput = {
    idempotencyKey: "playwright-e2e-order-0001",
    name: "عميل اختبار اصطناعي",
    phone: "01012345678",
    governorate: "الجيزة",
    address: "عنوان اختبار اصطناعي - شارع الاختبار",
    notes: "E2E synthetic only",
    couponCode: "TEST10",
    items: [{ id: "test-oud", size: "50", qty: 1 }]
  };
  const first = await page.request.post("/api/orders", { data: orderInput });
  expect(first.status()).toBe(201);
  const firstBody = await first.json();

  const replay = await page.request.post("/api/orders", { data: orderInput });
  expect(replay.status()).toBe(200);
  expect((await replay.json()).orderId).toBe(firstBody.orderId);

  const catalog = await page.request.get("/api/products/test-oud");
  expect(catalog.ok()).toBeTruthy();
  expect((await catalog.json()).product.stock).toBe(4);

  const tracked = await page.request.get(
    `/api/orders/track?id=${firstBody.orderId}&phone=01012345678`
  );
  expect(tracked.ok()).toBeTruthy();
  expect((await tracked.json()).order.id).toBe(firstBody.orderId);
});

test("customer and administrator sessions work with synthetic credentials", async ({ page }, testInfo) => {
  const email = `e2e-${Date.now()}-${testInfo.retry}@example.test`;
  const registration = await page.request.post("/api/auth/register", {
    data: {
      name: "عميل اختبار",
      email,
      password: "Synthetic-E2E-Password-2026"
    }
  });
  expect(registration.status()).toBe(201);

  const me = await page.request.get("/api/auth/me");
  expect(me.ok()).toBeTruthy();
  expect((await me.json()).user.email).toBe(email);

  await page.request.post("/api/auth/logout");
  const loggedOut = await page.request.get("/api/auth/me");
  expect((await loggedOut.json()).user).toBeNull();

  await page.goto("/admin.html");
  await expect(page.locator("body")).toContainText(/تسجيل الدخول|لوحة التحكم/);
  const adminLogin = await page.request.post("/api/admin/login", {
    data: { password: "synthetic-admin-password" }
  });
  expect(adminLogin.ok()).toBeTruthy();
  const admin = await adminLogin.json();
  const summary = await page.request.get("/api/admin/summary", {
    headers: { Authorization: `Bearer ${admin.token}` }
  });
  expect(summary.ok()).toBeTruthy();
});
