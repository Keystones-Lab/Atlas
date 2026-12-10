// Analytics consent banner and click tracking.
//
// Two setups, chosen at build time:
// - Google Tag Manager (GTM_ID): the container loads from <head> on every page
//   with Consent Mode v2 set to "denied". Accepting the banner grants
//   analytics_storage; GA4 and any other tags are configured inside GTM.
// - Google Analytics 4 only (GA_MEASUREMENT_ID, no GTM): gtag.js loads after
//   the visitor accepts.
// With neither, nothing is loaded and no banner is shown.
const GA_MEASUREMENT_ID = "{{GA_MEASUREMENT_ID}}";

(function () {
  const useGtm = window.hunchTagManager === true;
  const useGa = !useGtm && /^G-[A-Z0-9]+$/.test(GA_MEASUREMENT_ID);
  if (!useGtm && !useGa) return;

  const KEY = "hunch-analytics-consent";
  window.dataLayer = window.dataLayer || [];
  function gtag() { window.dataLayer.push(arguments); }
  window.gtag = window.gtag || gtag;

  function stored() {
    try { return localStorage.getItem(KEY); } catch (e) { return null; }
  }

  if (useGa) {
    // Consent Mode v2: everything is denied until the visitor accepts.
    gtag("consent", "default", {
      ad_storage: "denied",
      ad_user_data: "denied",
      ad_personalization: "denied",
      analytics_storage: "denied",
    });
  }

  let loaded = false;
  function grant() {
    if (loaded) return;
    loaded = true;
    gtag("consent", "update", { analytics_storage: "granted" });
    if (useGtm) {
      return;
    }
    const s = document.createElement("script");
    s.async = true;
    s.src = "https://www.googletagmanager.com/gtag/js?id=" + GA_MEASUREMENT_ID;
    document.head.appendChild(s);
    gtag("js", new Date());
    gtag("config", GA_MEASUREMENT_ID, { anonymize_ip: true });
  }

  // Count clicks on anything marked data-track="name": downloads, GitHub, stars.
  // The container is a Google tag, which reads gtag() events (not plain dataLayer
  // events) and applies Consent Mode itself. Without GTM, send only after consent.
  document.addEventListener("click", function (event) {
    const el = event.target.closest("[data-track]");
    if (!el) return;
    if (useGtm || stored() === "granted") {
      gtag("event", el.dataset.track, { link_url: el.href || "", page_location: location.href });
    }
  });

  // The demo video: one event when it first starts and one when it finishes.
  // Media events don't bubble, so listen in the capture phase.
  const sent = new Set();
  function videoEvent(event, name) {
    const video = event.target;
    if (!(video instanceof HTMLVideoElement) || !video.dataset.video) return;
    const key = video.dataset.video + name;
    if (sent.has(key)) return;
    sent.add(key);
    if (useGtm || stored() === "granted") {
      gtag("event", name, { video_title: video.getAttribute("aria-label") || "", page_location: location.href });
    }
  }
  document.addEventListener("play", function (e) { videoEvent(e, "video_play"); }, true);
  document.addEventListener("ended", function (e) { videoEvent(e, "video_complete"); }, true);

  const choice = stored();
  if (choice === "granted") return grant();
  if (choice === "denied") return;

  const bar = document.createElement("div");
  bar.className = "consent";
  bar.setAttribute("role", "dialog");
  bar.setAttribute("aria-label", "Cookie consent");
  bar.innerHTML =
    '<p>This site uses analytics cookies to count visits. The app itself sends nothing. <a href="/privacy">Privacy</a></p>' +
    '<div><button type="button" data-choice="denied" class="btn btn-ghost">Decline</button>' +
    '<button type="button" data-choice="granted" class="btn">Accept</button></div>';
  bar.addEventListener("click", function (event) {
    const value = event.target.dataset && event.target.dataset.choice;
    if (!value) return;
    try { localStorage.setItem(KEY, value); } catch (e) {}
    bar.remove();
    if (value === "granted") grant();
  });
  if (document.body) document.body.appendChild(bar);
  else document.addEventListener("DOMContentLoaded", function () { document.body.appendChild(bar); });
})();
