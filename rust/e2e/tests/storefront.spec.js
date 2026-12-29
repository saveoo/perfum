const { test, expect } = require("@playwright/test");

test("storefront and checkout use the synthetic Rust backend", async ({ page }, testInfo) => {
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
  await page.locator('#cart-items [data-qty-delta="1"]').click();
  await expect(page.locator("#cart-count")).toHaveText("2");
  await page.locator('#cart-items [data-qty-delta="-1"]').click();
  await expect(page.locator("#cart-count")).toHaveText("1");
  await page.locator('#cart-items [data-remove="test-oud"]').click();
  await expect(page.locator("#cart-count")).toHaveText("0");

  await page.goto("/product.html?id=test-oud");
  await expect(page).toHaveTitle(/عود الاختبار/);

  const coupon = await page.request.post("/api/coupons/validate", {
    data: { code: "TEST10", subtotal: 780 }
  });
  expect(coupon.ok()).toBeTruthy();

  const stockBeforeResponse = await page.request.get("/api/products/test-oud");
  const stockBefore = (await stockBeforeResponse.json()).product.stock;
  const orderInput = {
    idempotencyKey: `playwright-e2e-order-${Date.now()}-${testInfo.retry}`,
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

  const replayWithChangedPayload = await page.request.post("/api/orders", {
    data: { ...orderInput, notes: "changed payload must not replay" }
  });
  expect(replayWithChangedPayload.status()).toBe(409);

  const invalidCoupon = await page.request.post("/api/coupons/validate", {
    data: { code: "NOT-A-REAL-COUPON" }
  });
  expect(invalidCoupon.ok()).toBeFalsy();

  const oversell = await page.request.post("/api/orders", {
    data: {
      ...orderInput,
      idempotencyKey: "playwright-e2e-oversell-0002",
      couponCode: "",
      items: [{ id: "test-oud", size: "50", qty: 51 }]
    }
  });
  expect(oversell.status()).toBe(400);

  const catalog = await page.request.get("/api/products/test-oud");
  expect(catalog.ok()).toBeTruthy();
  expect((await catalog.json()).product.stock).toBe(stockBefore - 1);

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

  const accountOrder = await page.request.post("/api/orders", {
    data: {
      idempotencyKey: `customer-account-order-${Date.now()}-0001`,
      name: "عميل حساب اختبار",
      phone: "01012345678",
      governorate: "الجيزة",
      address: "عنوان اختبار حساب العميل - شارع الاختبار",
      items: [{ id: "test-oud", size: "50", qty: 1 }]
    }
  });
  expect(accountOrder.status()).toBe(201);
  const accountOrders = await page.request.get("/api/account/orders");
  expect(accountOrders.ok()).toBeTruthy();
  expect((await accountOrders.json()).orders.length).toBeGreaterThan(0);

  await page.request.post("/api/auth/logout");
  const loggedOut = await page.request.get("/api/auth/me");
  expect((await loggedOut.json()).user).toBeNull();

  const customerLogin = await page.request.post("/api/auth/login", {
    data: { email, password: "Synthetic-E2E-Password-2026" }
  });
  expect(customerLogin.ok()).toBeTruthy();
  expect((await (await page.request.get("/api/auth/me")).json()).user.email).toBe(email);
  await page.request.post("/api/auth/logout");

  const secondRegistration = await page.request.post("/api/auth/register", {
    data: {
      name: "عميل آخر للاختبار",
      email: `e2e-other-${Date.now()}-${testInfo.retry}@example.test`,
      password: "Synthetic-E2E-Password-2026"
    }
  });
  expect(secondRegistration.status()).toBe(201);
  const otherCustomerOrders = await page.request.get("/api/account/orders");
  expect(otherCustomerOrders.ok()).toBeTruthy();
  expect((await otherCustomerOrders.json()).orders).toHaveLength(0);
  await page.request.post("/api/auth/logout");

  await page.goto("/admin.html");
  await expect(page.locator("#login-view")).toBeVisible();
  await page.locator("#admin-password").fill("synthetic-admin-password");
  await page.locator("#login-form button[type=submit]").click();
  await expect(page.locator("#dashboard-view")).toBeVisible();
  await expect(page.locator("#login-view")).toBeHidden();
  await expect(page.locator("#overview-view")).toContainText("الطلبات");
  await page.locator('[data-tab="orders"]').click();
  await expect(page.locator("#tab-content")).toContainText("عدد النتائج:");
  for (const tab of [
    "products", "customers", "reports", "analytics", "coupons", "reviews",
    "messages", "newsletter", "auth-events", "staff", "audit-log", "settings"
  ]) {
    await page.locator(`[data-tab="${tab}"]`).click();
    await expect(page.locator("#tab-content")).not.toContainText("جارٍ تحميل البيانات");
    await expect(page.locator("#tab-content")).not.toContainText("تعذّر تحميل البيانات");
    await expect(page.locator("#tab-content")).not.toBeEmpty();
  }
});


test("administrator can operate every migrated non-employee module with synthetic data", async ({ page }, testInfo) => {
  const suffix = `${Date.now()}${testInfo.retry}`;
  const productId = `e2e-admin-${suffix}`;
  const couponCode = `E2E${suffix.slice(-8)}`;
  const unauthorized = await page.request.get("/api/admin/orders");
  expect(unauthorized.status()).toBe(401);
  const unauthorizedOrderExport = await page.request.get("/api/admin/orders/export");
  expect(unauthorizedOrderExport.status()).toBe(401);
  const unauthorizedCustomerExport = await page.request.get("/api/admin/customers/export");
  expect(unauthorizedCustomerExport.status()).toBe(401);
  const unauthorizedNewsletterExport = await page.request.get("/api/admin/newsletter/export");
  expect(unauthorizedNewsletterExport.status()).toBe(401);

  const login = await page.request.post("/api/admin/login", {
    data: { password: "synthetic-admin-password" }
  });
  expect(login.ok()).toBeTruthy();
  const { token } = await login.json();
  const api = async (method, url, data) => page.request.fetch(url, {
    method,
    headers: { Authorization: `Bearer ${token}` },
    ...(data === undefined ? {} : { data })
  });

  const dashboard = await api("GET", "/api/admin/summary");
  expect(dashboard.ok()).toBeTruthy();
  expect((await dashboard.json()).productsCount).toBeGreaterThan(0);

  const orderList = await api("GET", "/api/admin/orders?page=1&limit=25");
  expect(orderList.ok()).toBeTruthy();
  const orderPage = await orderList.json();
  expect(orderPage.orders.length).toBeGreaterThan(0);
  const orderId = orderPage.orders[0].id;
  const orderExport = await api("GET", "/api/admin/orders/export");
  expect(orderExport.ok()).toBeTruthy();
  expect(orderExport.headers()["content-type"]).toContain("text/csv");
  expect(await orderExport.text()).toContain("customer_name,phone");

  const customerExport = await api("GET", "/api/admin/customers/export");
  expect(customerExport.ok()).toBeTruthy();
  expect(customerExport.headers()["content-type"]).toContain("text/csv");
  expect(await customerExport.text()).toContain("customer_name");

  const customerPhone = orderPage.orders[0].phone;
  expect(customerPhone).toBeTruthy();
  const customerDetail = await api("GET", `/api/admin/customers/${encodeURIComponent(customerPhone)}`);
  expect(customerDetail.ok()).toBeTruthy();
  const customerRecord = (await customerDetail.json()).customer;
  expect(customerRecord.phone).toBe(customerPhone);
  expect(customerRecord.orders.length).toBeGreaterThan(0);


  const detail = await api("GET", `/api/admin/orders/${orderId}`);
  expect(detail.ok()).toBeTruthy();
  expect((await detail.json()).order.id).toBe(orderId);

  const status = await api("PATCH", `/api/admin/orders/${orderId}`, {
    status: "confirmed",
    note: "Synthetic E2E status change"
  });
  expect(status.ok()).toBeTruthy();

  const note = await api("POST", `/api/admin/orders/${orderId}/notes`, {
    note: "Synthetic internal E2E note"
  });
  expect(note.status()).toBe(201);
  const detailAfterNote = await api("GET", `/api/admin/orders/${orderId}`);
  expect(JSON.stringify((await detailAfterNote.json()).order.internalNotes))
    .toContain("Synthetic internal E2E note");

  const products = await api("GET", "/api/admin/products");
  expect(products.ok()).toBeTruthy();
  expect((await products.json()).products.length).toBeGreaterThan(0);

  const createProduct = await api("POST", "/api/admin/products", {
    id: productId,
    name: "منتج إدارة اصطناعي",
    category: "oud",
    family: "عود واختبار",
    badge: "اختبار",
    image: "images/hero-oud.jpg",
    shortNotes: "اختبار",
    description: "بيانات اصطناعية",
    topNotes: "زعفران",
    heartNotes: "ورد",
    baseNotes: "عنبر",
    price50: 250,
    price100: 400,
    stock: 9
  });
  expect(createProduct.status()).toBe(201);

  const updateProduct = await api("PATCH", `/api/admin/products/${productId}`, {
    name: "منتج إدارة اصطناعي معدل",
    stock: 7
  });
  expect(updateProduct.ok()).toBeTruthy();
  expect((await updateProduct.json()).product.stock).toBe(7);

  const archiveProduct = await api("DELETE", `/api/admin/products/${productId}`);
  expect(archiveProduct.ok()).toBeTruthy();
  const archivedProducts = await api("GET", "/api/admin/products?archived=1");
  expect(JSON.stringify(await archivedProducts.json())).toContain(productId);

  const couponList = await api("GET", "/api/admin/coupons");
  expect(couponList.ok()).toBeTruthy();
  const createCoupon = await api("POST", "/api/admin/coupons", {
    code: couponCode,
    percent: 20,
    usageLimit: 3,
    expiresAt: ""
  });
  expect(createCoupon.status()).toBe(201);
  const updateCoupon = await api("PATCH", `/api/admin/coupons/${couponCode}`, {
    active: false,
    percent: 15
  });
  expect(updateCoupon.ok()).toBeTruthy();
  const deleteCoupon = await api("DELETE", `/api/admin/coupons/${couponCode}`);
  expect(deleteCoupon.ok()).toBeTruthy();

  const customers = await api("GET", "/api/admin/customers");
  expect(customers.ok()).toBeTruthy();
  const customerPayload = await customers.json();
  expect(JSON.stringify(customerPayload)).not.toMatch(/password_hash|totp_secret|session_token/i);

  for (const endpoint of [
    "/api/admin/messages",
    "/api/admin/newsletter",
    "/api/admin/reviews",
    "/api/admin/reports",
    "/api/admin/analytics",
    "/api/admin/audit-log",
    "/api/admin/auth-events",
    "/api/admin/staff",
    "/api/admin/orders/alerts"
  ]) {
    const response = await api("GET", endpoint);
    expect(response.ok(), endpoint).toBeTruthy();
  }

  const messagesResponse = await api("GET", "/api/admin/messages");
  expect(messagesResponse.ok()).toBeTruthy();
  const syntheticMessage = (await messagesResponse.json()).messages
    .find((message) => message.message === "SYNTHETIC-E2E-MESSAGE");
  expect(syntheticMessage).toBeTruthy();
  const messageStatus = await api("PATCH", `/api/admin/messages/${syntheticMessage.id}`, {
    status: "replied"
  });
  expect(messageStatus.ok()).toBeTruthy();
  const updatedMessages = await api("GET", "/api/admin/messages");
  expect((await updatedMessages.json()).messages
    .find((message) => message.id === syntheticMessage.id).status).toBe("replied");
  const deleteMessage = await api("DELETE", `/api/admin/messages/${syntheticMessage.id}`);
  expect(deleteMessage.ok()).toBeTruthy();

  const newsletterResponse = await api("GET", "/api/admin/newsletter");
  expect(newsletterResponse.ok()).toBeTruthy();
  const syntheticSubscriber = (await newsletterResponse.json()).subscribers
    .find((subscriber) => subscriber.email === "newsletter-e2e@example.test");
  expect(syntheticSubscriber).toBeTruthy();
  const newsletterExport = await api("GET", "/api/admin/newsletter/export");
  expect(newsletterExport.ok()).toBeTruthy();
  expect(await newsletterExport.text()).toContain("newsletter-e2e@example.test");
  const deleteSubscriber = await api(
    "DELETE", `/api/admin/newsletter/${syntheticSubscriber.id}`
  );
  expect(deleteSubscriber.ok()).toBeTruthy();

  const reviewsResponse = await api("GET", "/api/admin/reviews");
  expect(reviewsResponse.ok()).toBeTruthy();
  const syntheticReview = (await reviewsResponse.json()).reviews
    .find((review) => review.comment === "SYNTHETIC-E2E-REVIEW");
  expect(syntheticReview).toBeTruthy();
  const deleteReview = await api("DELETE", `/api/admin/reviews/${syntheticReview.id}`);
  expect(deleteReview.ok()).toBeTruthy();
  const reviewsAfterDelete = await api("GET", "/api/admin/reviews");
  expect((await reviewsAfterDelete.json()).reviews
    .some((review) => review.id === syntheticReview.id)).toBeFalsy();

  const auditLog = await api("GET", "/api/admin/audit-log");
  expect(auditLog.ok()).toBeTruthy();
  expect(JSON.stringify(await auditLog.json()))
    .toContain("newsletter_subscriber_deleted");

  const staff = await api("GET", "/api/admin/staff");
  expect(staff.ok()).toBeTruthy();
  expect(JSON.stringify(await staff.json())).not.toMatch(/password_hash|totp_secret/i);

  const imageUpload = await api("POST", "/api/admin/upload", {
    dataUrl: "data:image/png;base64,iVBORw0KGgo="
  });
  expect(imageUpload.status()).toBe(201);
  const imagePath = (await imageUpload.json()).path;
  expect(imagePath).toMatch(/^images\/prod-[a-f0-9]{24}\.png$/);
  const publicImage = await page.request.get(`/${imagePath}`);
  expect(publicImage.ok()).toBeTruthy();

  const spoofedImage = await api("POST", "/api/admin/upload", {
    dataUrl: "data:image/png;base64,bm90LWFuLWltYWdl"
  });
  expect(spoofedImage.status()).toBe(400);

  const logout = await api("POST", "/api/admin/logout");
  expect(logout.ok()).toBeTruthy();
  const deniedAfterLogout = await page.request.get("/api/admin/summary", {
    headers: { Authorization: `Bearer ${token}` }
  });
  expect(deniedAfterLogout.status()).toBe(401);
});


test("customer completes the real checkout form with valid and invalid coupons", async ({ page }, testInfo) => {
  const email = `e2e-checkout-${Date.now()}-${testInfo.retry}@example.test`;
  const registration = await page.request.post("/api/auth/register", {
    data: {
      name: "عميل إتمام اختبار",
      email,
      password: "Synthetic-E2E-Password-2026"
    }
  });
  expect(registration.status()).toBe(201);

  await page.goto("/shop.html");
  await page.locator('[data-add="test-oud"]').click();
  await expect(page.locator("#cart-count")).toHaveText("1");
  await page.goto("/checkout.html");
  await expect(page.locator("#order-form")).toBeVisible();

  await page.locator('input[name="phone"]').fill("01012345678");
  await page.locator('select[name="governorate"]').selectOption({ label: "الجيزة" });
  await page.locator('textarea[name="address"]').fill("الجيزة، شارع اختبار الحاوية، عمارة 10، شقة 2");

  await page.locator("#coupon-input").fill("INVALID-E2E");
  await page.locator("#coupon-btn").click();
  await expect(page.locator("#coupon-feedback")).toContainText(/غير|صالح|كوبون/);

  await page.locator("#coupon-input").fill("TEST10");
  await page.locator("#coupon-btn").click();
  await expect(page.locator("#coupon-feedback")).toContainText("تم تطبيق خصم");
  await expect(page.locator("#summary-totals")).toContainText("خصم");

  await page.locator("#order-submit").click();
  await expect(page.locator("#checkout-root")).toContainText("تم تسجيل طلبك");
  const trackingLink = page.locator('#checkout-root a[href^="track.html"]');
  await expect(trackingLink).toBeVisible();
  await trackingLink.click();
  await expect(page.locator("body")).toContainText(/طلب|تتبّع|حالة/);
});


test("customer registers, logs out and logs back in through the account page", async ({ page }, testInfo) => {
  const email = `e2e-account-ui-${Date.now()}-${testInfo.retry}@example.test`;
  await page.goto("/account.html");
  await page.locator('[data-mode="register"]').click();
  await page.locator('#register-form input[name="name"]').fill("عميل واجهة الحساب");
  await page.locator('#register-form input[name="email"]').fill(email);
  await page.locator('#register-form input[name="password"]').fill("Synthetic-E2E-Password-2026");
  await page.locator('#register-form button[type="submit"]').click();
  await expect(page.locator("#logout-btn")).toBeVisible();
  await expect(page.locator("#account-orders")).toBeVisible();

  await page.locator("#logout-btn").click();
  await expect(page.locator("#login-form")).toBeVisible();
  await page.locator('#login-form input[name="email"]').fill(email);
  await page.locator('#login-form input[name="password"]').fill("Synthetic-E2E-Password-2026");
  await page.locator('#login-form button[type="submit"]').click();
  await expect(page.locator("#logout-btn")).toBeVisible();
  await expect(page.locator("#account-orders")).toBeVisible();
});


test("public contact, newsletter, analytics and verified-purchase reviews work end to end", async ({ page }, testInfo) => {
  const suffix = `${Date.now()}-${testInfo.retry}`;
  const email = `e2e-review-${suffix}@example.test`;
  const registration = await page.request.post("/api/auth/register", {
    data: {
      name: "عميل تقييم اختبار",
      email,
      password: "Synthetic-E2E-Password-2026"
    }
  });
  expect(registration.status()).toBe(201);

  const order = await page.request.post("/api/orders", {
    data: {
      idempotencyKey: `verified-review-order-${suffix}`,
      name: "عميل تقييم اختبار",
      phone: "01012345678",
      governorate: "الجيزة",
      address: "عنوان اصطناعي لاختبار التقييم",
      items: [{ id: "test-oud", size: "50", qty: 1 }]
    }
  });
  expect(order.status()).toBe(201);
  const orderId = (await order.json()).orderId;

  const adminLogin = await page.request.post("/api/admin/login", {
    data: { password: "synthetic-admin-password" }
  });
  expect(adminLogin.ok()).toBeTruthy();
  const { token } = await adminLogin.json();
  const adminApi = async (method, url, data) => page.request.fetch(url, {
    method,
    headers: { Authorization: `Bearer ${token}` },
    ...(data === undefined ? {} : { data })
  });

  const delivered = await adminApi("PATCH", `/api/admin/orders/${orderId}`, {
    status: "delivered",
    note: "Synthetic delivered order for review eligibility"
  });
  expect(delivered.ok()).toBeTruthy();

  const reviewsBefore = await page.request.get("/api/products/test-oud/reviews");
  expect(reviewsBefore.ok()).toBeTruthy();
  expect((await reviewsBefore.json()).canReview).toBeTruthy();

  const reviewAttempts = await Promise.all([
    page.request.post("/api/products/test-oud/reviews", {
      data: { rating: 5, comment: "تجربة اختبار اصطناعية ممتازة للمنتج." }
    }),
    page.request.post("/api/products/test-oud/reviews", {
      data: { rating: 4, comment: "محاولة متزامنة اصطناعية ثانية." }
    })
  ]);
  expect(reviewAttempts.map((response) => response.status()).sort((a, b) => a - b))
    .toEqual([201, 409]);
  const acceptedReview = reviewAttempts.find((response) => response.status() === 201);
  expect((await acceptedReview.json()).verifiedPurchase).toBeTruthy();

  const reviewsAfter = await page.request.get("/api/products/test-oud/reviews");
  const reviewState = await reviewsAfter.json();
  expect(reviewState.alreadyReviewed).toBeTruthy();
  expect(reviewState.canReview).toBeFalsy();

  const duplicateReview = await page.request.post("/api/products/test-oud/reviews", {
    data: { rating: 4, comment: "محاولة تقييم ثانية اصطناعية." }
  });
  expect(duplicateReview.status()).toBe(409);

  const contact = await page.request.post("/api/contact", {
    data: {
      name: "عميل تواصل اصطناعي",
      phone: "01012345678",
      email: `contact-${suffix}@example.test`,
      message: `رسالة تواصل اصطناعية لاختبار النظام ${suffix}`
    }
  });
  expect(contact.status()).toBe(201);

  const invalidNewsletter = await page.request.post("/api/newsletter", {
    data: { email: "not-an-email" }
  });
  expect(invalidNewsletter.status()).toBe(400);
  const newsletter = await page.request.post("/api/newsletter", {
    data: { email }
  });
  expect(newsletter.status()).toBe(201);
  const duplicateNewsletter = await page.request.post("/api/newsletter", {
    data: { email }
  });
  expect(duplicateNewsletter.status()).toBe(201);

  const analytics = await page.request.post("/api/analytics/event", {
    headers: { "user-agent": "Mozilla/5.0 Chrome/120.0.0.0 Safari/537.36" },
    data: {
      visitorId: "123e4567-e89b-42d3-a456-426614174000",
      path: "/shop.html",
      type: "pageview"
    }
  });
  expect(analytics.status()).toBe(202);

  const adminReviews = await adminApi("GET", "/api/admin/reviews");
  expect(adminReviews.ok()).toBeTruthy();
  const createdReview = (await adminReviews.json()).reviews
    .find((entry) => entry.comment === "تجربة اختبار اصطناعية ممتازة للمنتج.");
  expect(createdReview).toBeTruthy();

  const uploadImage = await adminApi("POST", "/api/admin/upload", {
    dataUrl: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/m0sAAAAASUVORK5CYII="
  });
  expect(uploadImage.status()).toBe(201);
  const uploadedPath = (await uploadImage.json()).path;
  expect(uploadedPath).toMatch(/^images\\/prod-[a-f0-9]{24}\\.png$/);
  const uploadedAsset = await page.request.get(`/${uploadedPath}`);
  expect(uploadedAsset.status()).toBe(200);
  expect((await uploadedAsset.body()).subarray(0, 8).toString("hex"))
    .toBe("89504e470d0a1a0a");

  const adminMessages = await adminApi("GET", "/api/admin/messages");
  expect(adminMessages.ok()).toBeTruthy();
  const createdMessage = (await adminMessages.json()).messages
    .find((entry) => entry.message.includes(suffix));
  expect(createdMessage).toBeTruthy();

  const adminNewsletter = await adminApi("GET", "/api/admin/newsletter");
  expect(adminNewsletter.ok()).toBeTruthy();
  const createdSubscriber = (await adminNewsletter.json()).subscribers
    .find((entry) => entry.email === email);
  expect(createdSubscriber).toBeTruthy();

  const deleteReview = await adminApi("DELETE", `/api/admin/reviews/${createdReview.id}`);
  expect(deleteReview.ok()).toBeTruthy();
  const eligibilityAfterModeration = await page.request.get("/api/products/test-oud/reviews");
  expect((await eligibilityAfterModeration.json()).canReview).toBeTruthy();
  const deleteMessage = await adminApi("DELETE", `/api/admin/messages/${createdMessage.id}`);
  expect(deleteMessage.ok()).toBeTruthy();
  const deleteSubscriber = await adminApi(
    "DELETE", `/api/admin/newsletter/${createdSubscriber.id}`
  );
  expect(deleteSubscriber.ok()).toBeTruthy();
});
