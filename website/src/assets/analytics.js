// Google Analytics 4 with a consent banner.
// The Measurement ID comes from the GA_MEASUREMENT_ID environment variable at
// build time. Without it nothing is loaded and no banner is shown.
const GA_MEASUREMENT_ID = "{{GA_MEASUREMENT_ID}}";

(function () {
  if (!/^G-[A-Z0-9]+$/.test(GA_MEASUREMENT_ID)) return;

  const KEY = "atlas-analytics-consent";
  window.dataLayer = window.dataLayer || [];
  function gtag() { window.dataLayer.push(arguments); }
  window.gtag = gtag;

  // Consent Mode v2: everything is denied until the visitor accepts.
  gtag("consent", "default", {
    ad_storage: "denied",
    ad_user_data: "denied",
    ad_personalization: "denied",
    analytics_storage: "denied",
  });

  function load() {
    gtag("consent", "update", { analytics_storage: "granted" });
    const s = document.createElement("script");
    s.async = true;
    s.src = "https://www.googletagmanager.com/gtag/js?id=" + GA_MEASUREMENT_ID;
    document.head.appendChild(s);
    gtag("js", new Date());
    gtag("config", GA_MEASUREMENT_ID, { anonymize_ip: true });
  }

  // Count clicks on anything marked data-track="name": downloads, GitHub, stars.
  document.addEventListener("click", function (event) {
    const el = event.target.closest("[data-track]");
    if (el && localStorage.getItem(KEY) === "granted") {
      gtag("event", el.dataset.track, { link_url: el.href || "" });
    }
  });

  const choice = localStorage.getItem(KEY);
  if (choice === "granted") return load();
  if (choice === "denied") return;

  const bar = document.createElement("div");
  bar.className = "consent";
  bar.setAttribute("role", "dialog");
  bar.setAttribute("aria-label", "Cookie consent");
  bar.innerHTML =
    '<p>We use Google Analytics cookies to count visits to this website. The Atlas app itself sends nothing. <a href="/privacy">Privacy</a></p>' +
    '<div><button type="button" data-choice="denied" class="btn btn-ghost">Decline</button>' +
    '<button type="button" data-choice="granted" class="btn">Accept</button></div>';
  bar.addEventListener("click", function (event) {
    const value = event.target.dataset && event.target.dataset.choice;
    if (!value) return;
    localStorage.setItem(KEY, value);
    bar.remove();
    if (value === "granted") load();
  });
  if (document.body) document.body.appendChild(bar);
  else document.addEventListener("DOMContentLoaded", function () { document.body.appendChild(bar); });
})();
