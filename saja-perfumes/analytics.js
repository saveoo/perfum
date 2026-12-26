/* Privacy-limited Saja analytics. Deliberately not included by storefront pages until the privacy notice is approved. */
(() => {
  const path = window.location.pathname || "/";
  const agent = String(navigator.userAgent || "").toLowerCase();
  if (path.startsWith("/admin") || sessionStorage.getItem("saja_admin_token") || navigator.webdriver) return;
  if (["bot", "crawler", "spider", "slurp", "headless", "preview"].some((part) => agent.includes(part))) return;
  let visitorId = "";
  try {
    visitorId = localStorage.getItem("saja_visitor_id") || "";
    if (!/^[0-9a-f-]{36}$/i.test(visitorId)) {
      visitorId = typeof crypto.randomUUID === "function" ? crypto.randomUUID() : "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (character) => { const random = crypto.getRandomValues(new Uint8Array(1))[0] % 16; return (character === "x" ? random : (random & 3) | 8).toString(16); });
      localStorage.setItem("saja_visitor_id", visitorId);
    }
  } catch { return; }
  const pagePath = path.slice(0, 200); // pathname only: never send query strings, fragments or referrers.
  const send = (type) => {
    if (document.visibilityState === "hidden" && type === "heartbeat") return;
    fetch("/api/analytics/event", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ visitorId, path: pagePath, type }),
      credentials: "omit",
      cache: "no-store",
      referrerPolicy: "no-referrer",
      keepalive: true
    }).catch(() => {});
  };
  send("pageview");
  send("heartbeat");
  window.setInterval(() => send("heartbeat"), 30000);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible") send("heartbeat");
  });
})();