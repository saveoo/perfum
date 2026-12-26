(() => {
  "use strict";

  const PERSON_ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><circle cx="12" cy="8" r="3.5"></circle><path d="M5 20c.6-3.6 3.1-5.5 7-5.5s6.4 1.9 7 5.5"></path></svg>';
  const CART_ICON_SELECTOR = ".cart-trigger";
  let refreshVersion = 0;

  function ensureActions(headerInner) {
    let actions = headerInner.querySelector(".header-actions");
    if (!actions) {
      actions = document.createElement("div");
      actions.className = "header-actions";
      headerInner.appendChild(actions);
    }
    return actions;
  }

  function removeLegacyAccountLinks(header) {
    header.querySelectorAll('.main-nav a[href="account.html"], .main-nav a[href^="account.html?"], .mobile-nav-panel a[href="account.html"], .mobile-nav-panel a[href^="account.html?"]').forEach((link) => link.remove());
  }

  function ensureMobileNavigation(header, nav, actions) {
    if (!header || !nav || !actions) return;
    let button = header.querySelector(".mobile-menu-btn");
    let panel = header.querySelector(".mobile-nav-panel");

    if (!button) {
      button = document.createElement("button");
      button.type = "button";
      button.className = "mobile-menu-btn";
      button.setAttribute("aria-label", "فتح القائمة");
      button.setAttribute("aria-expanded", "false");
      button.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><line x1="3" y1="6" x2="21" y2="6"></line><line x1="3" y1="12" x2="21" y2="12"></line><line x1="3" y1="18" x2="21" y2="18"></line></svg>';
      actions.appendChild(button);
    }

    if (!panel) {
      panel = document.createElement("nav");
      panel.className = "mobile-nav-panel";
      panel.setAttribute("aria-label", "قائمة الموبايل");
      panel.innerHTML = nav.innerHTML;
      header.appendChild(panel);
    }

    removeLegacyAccountLinks(header);
    if (!panel.id) panel.id = "saja-mobile-navigation";
    button.setAttribute("aria-controls", panel.id);
    if (button.dataset.menuBound === "true") return;
    button.dataset.menuBound = "true";

    const close = () => {
      panel.classList.remove("is-open");
      button.setAttribute("aria-expanded", "false");
      button.setAttribute("aria-label", "فتح القائمة");
    };
    button.addEventListener("click", () => {
      const open = !panel.classList.contains("is-open");
      panel.classList.toggle("is-open", open);
      button.setAttribute("aria-expanded", String(open));
      button.setAttribute("aria-label", open ? "إغلاق القائمة" : "فتح القائمة");
    });
    panel.addEventListener("click", (event) => {
      if (event.target.closest("a")) close();
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape") close();
    });
  }

  function createAccountControl(actions) {
    let slot = actions.querySelector(".account-action-slot");
    if (!slot) {
      slot = document.createElement("div");
      slot.className = "account-action-slot";
      slot.innerHTML = '<a class="account-trigger cart-trigger" href="account.html" data-auth-state="loading" aria-busy="true" aria-label="سجّل دخولك"><span class="account-trigger-label">سجّل دخولك</span><span class="account-trigger-icon">' + PERSON_ICON + '</span></a>';
      const cart = actions.querySelector(CART_ICON_SELECTOR);
      if (cart) actions.insertBefore(slot, cart);
      else actions.insertBefore(slot, actions.firstChild);
    }
    return slot;
  }

  function setState(slot, user) {
    const link = slot && slot.querySelector(".account-trigger");
    if (!link) return;
    const authenticated = Boolean(user && user.id);
    link.classList.toggle("is-authenticated", authenticated);
    link.dataset.authState = authenticated ? "authenticated" : "guest";
    link.setAttribute("aria-busy", "false");
    link.setAttribute("aria-label", authenticated ? "الملف الشخصي" : "سجّل دخولك");
    link.title = authenticated ? "الملف الشخصي" : "سجّل دخولك";
    link.href = "account.html";
  }

  async function refresh() {
    const version = ++refreshVersion;
    const response = await fetch("/api/auth/me", {
      method: "GET",
      credentials: "same-origin",
      cache: "no-store",
      headers: { Accept: "application/json" }
    });
    if (!response.ok) throw new Error("تعذّر التحقق من الجلسة");
    const data = await response.json();
    if (version !== refreshVersion) return;
    document.querySelectorAll(".account-action-slot").forEach((slot) => setState(slot, data.user || null));
  }

  function init() {
    document.querySelectorAll(".site-header .header-inner").forEach((headerInner) => {
      const header = headerInner.closest(".site-header");
      const actions = ensureActions(headerInner);
      const nav = headerInner.querySelector(".main-nav");
      if (nav) removeLegacyAccountLinks(header);
      createAccountControl(actions);
      ensureMobileNavigation(header, nav, actions);
    });

    refresh().catch(() => {
      document.querySelectorAll(".account-action-slot").forEach((slot) => setState(slot, null));
    });

    window.addEventListener("saja:auth-change", () => refresh().catch(() => {}));
    window.addEventListener("pageshow", () => refresh().catch(() => {}));
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init, { once: true });
  } else {
    init();
  }
})();