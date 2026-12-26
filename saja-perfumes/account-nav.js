(() => {
  "use strict";

  const ACCOUNT_URL = "account.html";
  const icon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="8" r="3.5"></circle><path d="M5 20c.6-3.6 3.1-5.5 7-5.5s6.4 1.9 7 5.5"></path></svg>';

  function ensureActions(headerInner) {
    let actions = headerInner.querySelector(".header-actions");
    if (actions) return actions;
    actions = document.createElement("div");
    actions.className = "header-actions";
    const movable = [...headerInner.children].filter((node) =>
      node !== headerInner.querySelector(".brand") &&
      node !== headerInner.querySelector(".main-nav") &&
      (node.matches("a,button") || node.classList.contains("mobile-menu-btn"))
    );
    movable.forEach((node) => actions.appendChild(node));
    headerInner.appendChild(actions);
    return actions;
  }

  function createAccountControl(actions) {
    let slot = actions.querySelector(".account-action-slot");
    if (slot) return slot;
    slot = document.createElement("div");
    slot.className = "account-action-slot";
    slot.innerHTML = '<a class="account-trigger" href="account.html" data-auth-state="loading" aria-busy="true" aria-label="جارٍ التحقق من الحساب"><span class="account-trigger-label">سجّل دخولك</span><span class="account-trigger-icon">' + icon + '</span></a>';
    const cart = actions.querySelector(".cart-trigger");
    if (cart) actions.insertBefore(slot, cart);
    else actions.insertBefore(slot, actions.firstChild);
    return slot;
  }

  function removeLegacyAccountLinks() {
    document.querySelectorAll(".site-header .header-inner > a[href]").forEach((link) => {
      if (/^(?:\\.\\/)?account\\.html(?:[?#].*)?$/.test(link.getAttribute("href") || "")) link.remove();
    });
    document.querySelectorAll(".main-nav a[href]").forEach((link) => {
      const href = link.getAttribute("href") || "";
      if (/^(?:\.\/)?account\.html(?:[?#].*)?$/.test(href)) link.remove();
    });
    document.querySelectorAll(".mobile-nav-panel a[href]").forEach((link) => {
      if (/^(?:\.\/)?account\.html(?:[?#].*)?$/.test(link.getAttribute("href") || "")) link.remove();
    });
  }

  function setState(slot, user) {
    const link = slot && slot.querySelector(".account-trigger");
    if (!link) return;
    const authenticated = Boolean(user);
    link.classList.toggle("is-authenticated", authenticated);
    link.dataset.authState = authenticated ? "authenticated" : "guest";
    link.setAttribute("aria-busy", "false");
    link.setAttribute("aria-label", authenticated ? "الذهاب إلى حسابك" : "سجّل دخولك");
    link.title = authenticated ? "حسابك" : "سجّل دخولك";
    const label = link.querySelector(".account-trigger-label");
    if (label) label.textContent = "سجّل دخولك";
    const graphic = link.querySelector(".account-trigger-icon");
    if (graphic) graphic.setAttribute("aria-hidden", "true");
  }

  async function refresh() {
    const response = await fetch("/api/auth/me", {
      method: "GET",
      credentials: "same-origin",
      cache: "no-store",
      headers: { "Accept": "application/json" }
    });
    if (!response.ok) throw new Error("تعذّر التحقق من الجلسة");
    const data = await response.json();
    document.querySelectorAll(".account-action-slot").forEach((slot) => setState(slot, data.user || null));
  }

  function init() {
    removeLegacyAccountLinks();
    document.querySelectorAll(".site-header .header-inner").forEach((headerInner) => {
      const actions = ensureActions(headerInner);
      createAccountControl(actions);
    });

    refresh().catch(() => {
      // If the session endpoint is temporarily unavailable, keep the sign-in path usable.
      document.querySelectorAll(".account-action-slot").forEach((slot) => setState(slot, null));
    });

    window.addEventListener("saja:auth-change", () => {
      refresh().catch(() => {});
    });
    window.addEventListener("pageshow", (event) => {
      if (event.persisted) refresh().catch(() => {});
    });
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init, { once: true });
  else init();
})();