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
      actions.appendChild(button);
      button.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><line x1="3" y1="6" x2="21" y2="6"></line><line x1="3" y1="12" x2="21" y2="12"></line><line x1="3" y1="18" x2="21" y2="18"></line></svg>';
    }

    if (!panel) {
      panel = document.createElement("nav");
      panel.className = "mobile-nav-panel";
      panel.setAttribute("aria-label", "قائمة الموبايل");
      panel.innerHTML = nav.innerHTML;
      header.appendChild(panel);
    }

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

  function injectAccountStyles() {
    if (document.getElementById("saja-account-nav-styles")) return;
    const style = document.createElement("style");
    style.id = "saja-account-nav-styles";
    style.textContent = `
      .site-header .header-inner .header-actions { display:inline-flex; align-items:center; gap:10px; }
      .site-header .header-inner .account-action-slot { display:inline-flex; align-items:center; justify-content:center; flex:0 0 132px; width:132px; min-width:132px; }
      .site-header .header-inner a.account-trigger {
        box-sizing:border-box; position:relative; display:inline-flex !important; visibility:visible !important;
        align-items:center; justify-content:center; gap:8px; width:100%; min-height:38px; padding:8px 14px;
        overflow:hidden; border:1px solid var(--line, #d8d1c5); border-radius:999px;
        background:var(--surface, #fff); color:var(--ink, #25221e); text-decoration:none;
        font:500 .9rem/1.2 var(--font-ui, inherit); white-space:nowrap;
        transition:width 420ms cubic-bezier(.22,1,.36,1), min-height 420ms cubic-bezier(.22,1,.36,1), padding 420ms cubic-bezier(.22,1,.36,1), border-color 260ms ease, background-color 260ms ease, transform 180ms ease;
      }
      .site-header .header-inner .account-trigger[aria-busy="true"] { visibility:visible !important; }
      .site-header .header-inner .account-trigger-label { display:inline-block; max-width:110px; opacity:1; transform:translateY(0); transition:opacity 260ms ease, transform 420ms cubic-bezier(.22,1,.36,1), max-width 420ms cubic-bezier(.22,1,.36,1); }
      .site-header .header-inner .account-trigger-icon { display:inline-flex; align-items:center; justify-content:center; width:0; height:20px; overflow:hidden; opacity:0; transform:scale(.72) rotate(-8deg); transition:width 420ms cubic-bezier(.22,1,.36,1), opacity 260ms ease 80ms, transform 500ms cubic-bezier(.22,1,.36,1); }
      .site-header .header-inner .account-trigger-icon svg { display:block; width:20px; height:20px; flex:0 0 20px; }
      .site-header .header-inner .account-trigger.is-authenticated { width:44px; min-height:44px; padding:0; border-radius:50%; }
      .site-header .header-inner .account-trigger.is-authenticated .account-trigger-label { max-width:0; opacity:0; transform:translateY(-7px); }
      .site-header .header-inner .account-trigger.is-authenticated .account-trigger-icon { width:22px; height:22px; opacity:1; transform:scale(1) rotate(0); }
      .site-header .header-inner .account-trigger:active { transform:scale(.96); }
      @media (hover:hover) { .site-header .header-inner .account-trigger:hover { border-color:var(--accent, #9b8158); } }
      @media (max-width:780px) { .site-header .header-inner .account-action-slot { flex-basis:116px; width:116px; min-width:116px; } .site-header .header-inner .header-actions { gap:8px; } }
      @media (prefers-reduced-motion:reduce) { .site-header .header-inner .account-trigger, .site-header .header-inner .account-trigger * { transition:none !important; } }
    `;
    document.head.appendChild(style);
  }

  function init() {
    injectAccountStyles();
    removeLegacyAccountLinks();
    document.querySelectorAll(".site-header .header-inner").forEach((headerInner) => {
      const actions = ensureActions(headerInner);
      createAccountControl(actions);
      ensureMobileNavigation(headerInner.closest(".site-header"), headerInner.querySelector(".main-nav"), actions);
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