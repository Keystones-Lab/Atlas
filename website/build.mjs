// Builds the static site from src/ into dist/.
//
// It fills {{TOKENS}} in the pages from environment variables and from the app
// repository on GitHub: the latest release (for the download button) and
// CHANGELOG.md (for the changelog page). Settings, all optional:
//
//   SITE_URL                  Public origin. On Vercel it defaults to the production domain.
//   GTM_ID                    Google Tag Manager container, "GTM-…". Default: GTM-N7TMFFBS.
//                             Set it to "off" to drop the container.
//   GA_MEASUREMENT_ID         Google Analytics 4 ID, "G-…". Used only when GTM is off;
//                             with GTM, set up the GA4 tag inside the container.
//   GOOGLE_SITE_VERIFICATION  Search Console HTML-tag verification code.
//   MS_STORE_ID               Microsoft Store product ID; shows "Get it from Microsoft".
//   HUNCH_REPO                GitHub repository of the app. Default: Keystones-Lab/hunch
//   GITHUB_TOKEN              Raises the GitHub API rate limit for frequent builds.
//   CHANGELOG_FILE            Read the changelog from a local file instead (for previews).
import { cp, mkdir, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { marked } from "marked";

const env = process.env;
const REPO = env.HUNCH_REPO || "Keystones-Lab/hunch";
const SITE_URL = (
  env.SITE_URL ||
  (env.VERCEL_PROJECT_PRODUCTION_URL ? `https://${env.VERCEL_PROJECT_PRODUCTION_URL}` : "http://localhost:3000")
).replace(/\/+$/, "");
const GITHUB = `https://github.com/${REPO}`;
const isProduction = env.VERCEL_ENV === "production";
const GTM_ID = /^GTM-[A-Z0-9]+$/.test(env.GTM_ID ?? "") ? env.GTM_ID : env.GTM_ID ? "" : "GTM-N7TMFFBS";

const escape = (text) =>
  String(text).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const formatDate = (iso) =>
  new Date(iso).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

async function fetchGitHub(url, as = "json") {
  const headers = { "User-Agent": "hunch-website-build", Accept: "application/vnd.github+json" };
  if (env.GITHUB_TOKEN) headers.Authorization = `Bearer ${env.GITHUB_TOKEN}`;
  try {
    const response = await fetch(url, { headers });
    if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
    return as === "json" ? await response.json() : await response.text();
  } catch (error) {
    console.warn(`warning: could not fetch ${url}: ${error.message}`);
    return null;
  }
}

// ---- Data from the app repository ----
const releases = ((await fetchGitHub(`https://api.github.com/repos/${REPO}/releases?per_page=50`)) ?? [])
  .filter((r) => !r.draft && !r.prerelease);
const latest = releases[0];
// The offline installer is the Microsoft Store build; the website offers the small one.
const installer = latest?.assets.find((a) => /_x64-setup\.exe$/.test(a.name) && !/offline/.test(a.name));
const version = latest?.tag_name.replace(/^v/, "");
const changelogSource = env.CHANGELOG_FILE
  ? await readFile(env.CHANGELOG_FILE, "utf8")
  : await fetchGitHub(`https://raw.githubusercontent.com/${REPO}/main/CHANGELOG.md`, "text");

const sections = (changelogSource ?? "")
  .split(/^## \[/m)
  .slice(1)
  .map((chunk) => {
    const [heading, ...body] = chunk.split(/\r?\n/);
    const [, name, date] = heading.match(/^(.+?)\](?:\s*-\s*(\d{4}-\d{2}-\d{2}))?/) ?? [];
    return { name, date, body: body.join("\n").trim() };
  })
  .filter((s) => s.name && s.body);

// The newest changelog section as a short list for the home page.
function renderLatest() {
  const first = sections[0];
  if (!first) return `<p><a href="/changelog">Read the changelog</a></p>`;
  const items = [...first.body.matchAll(/^- (.+)$/gm)].slice(0, 5).map((m) => `<li>${marked.parseInline(m[1])}</li>`);
  const title = first.name === "Unreleased"
    ? "Coming in the next release"
    : `Version ${escape(first.name)}${first.date ? `, ${formatDate(first.date)}` : ""}`;
  return `<div><h3>${title}</h3><ul>${items.join("")}</ul><p><a href="/changelog">Full changelog →</a></p></div>`;
}

function renderChangelog() {
  if (!sections.length) {
    return `<p>The changelog could not be loaded. See <a href="${GITHUB}/releases">releases on GitHub</a>.</p>`;
  }
  const byTag = new Map(releases.map((r) => [r.tag_name.replace(/^v/, ""), r]));
  return sections
    .map((s) => {
      const upcoming = s.name === "Unreleased";
      const release = byTag.get(s.name);
      const id = upcoming ? "upcoming" : `v${s.name}`;
      const title = upcoming ? "Coming next" : `Version ${escape(s.name)}`;
      const meta = [
        s.date ? `<time datetime="${s.date}">${formatDate(s.date)}</time>` : "",
        release ? `<a href="${release.html_url}" data-track="changelog_release_click">Download from GitHub</a>` : "",
        upcoming ? "In development, not released yet" : "",
      ].filter(Boolean).join(" · ");
      return `<section class="release" id="${id}">
  <header><h2><a href="#${id}">${title}</a></h2><p>${meta}</p></header>
  <div>${marked.parse(s.body)}</div>
</section>`;
    })
    .join("\n");
}

// ---- Tokens ----
const tokens = {
  SITE_URL,
  GITHUB,
  // Goes right after <head>. Consent Mode v2 starts "denied" (or "granted" for a
  // visitor who already accepted). The GTM container loads after the page.
  GOOGLE_TAG: GTM_ID
    ? `<script>
  window.hunchTagManager = true;
  window.dataLayer = window.dataLayer || [];
  function gtag(){dataLayer.push(arguments);}
  var hunchConsent = null;
  try { hunchConsent = localStorage.getItem("hunch-analytics-consent"); } catch (e) {}
  gtag("consent", "default", {
    ad_storage: "denied", ad_user_data: "denied", ad_personalization: "denied",
    analytics_storage: hunchConsent === "granted" ? "granted" : "denied",
    wait_for_update: 500
  });
  dataLayer.push({ "gtm.start": new Date().getTime(), event: "gtm.js" });
  // Load the container once the page has rendered, so it never delays it.
  addEventListener("load", function () {
    setTimeout(function () {
      var s = document.createElement("script");
      s.async = true;
      s.src = "https://www.googletagmanager.com/gtm.js?id=${GTM_ID}";
      document.head.appendChild(s);
    }, 1);
  });
  </script>`
    : "",
  GA_MEASUREMENT_ID: /^G-[A-Z0-9]+$/.test(env.GA_MEASUREMENT_ID ?? "") ? env.GA_MEASUREMENT_ID : "",
  SITE_VERIFICATION: env.GOOGLE_SITE_VERIFICATION
    ? `<meta name="google-site-verification" content="${escape(env.GOOGLE_SITE_VERIFICATION)}">`
    : "",
  // Before the first release, send people to the project page rather than an empty releases list.
  DOWNLOAD_URL: installer?.browser_download_url ?? (releases.length ? `${GITHUB}/releases/latest` : GITHUB),
  DOWNLOAD_TEXT: installer ? "Download for Windows" : "Get it on GitHub",
  VERSION_NOTE: latest
    ? `Version ${escape(version)} · Windows 10 and 11 · Free and open source`
    : `Windows 10 and 11 · Free and open source`,
  SOFTWARE_VERSION_LD: version ? `"softwareVersion": "${escape(version)}",` : "",
  STORE_BUTTON: env.MS_STORE_ID
    ? `<a class="button button-secondary" href="https://apps.microsoft.com/detail/${encodeURIComponent(env.MS_STORE_ID)}" data-track="store_click">Get it from Microsoft</a>`
    : "",
  CHANGELOG: renderChangelog(),
  LATEST_CHANGES: renderLatest(),
  BUILD_DATE: new Date().toISOString().slice(0, 10),
};

// ---- Build ----
const fill = (text, file) =>
  text.replace(/\{\{([A-Z_]+)\}\}/g, (match, key) => {
    if (!(key in tokens)) throw new Error(`${file}: unknown token ${match}`);
    return tokens[key];
  });

await rm("dist", { recursive: true, force: true });
await cp("src", "dist", { recursive: true });

const pages = [];
async function walk(dir) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) await walk(path);
    else if ([".html", ".js", ".txt", ".xml"].includes(extname(entry.name))) {
      await writeFile(path, fill(await readFile(path, "utf8"), path));
      if (entry.name.endsWith(".html") && entry.name !== "404.html") pages.push(path);
    }
  }
}
await walk("dist");

// Each page's lastmod comes from the dateModified in its JSON-LD, when it has one.
const entries = await Promise.all(
  pages.map(async (p) => {
    const url = p.replace(/\\/g, "/").replace(/^dist\//, "/").replace(/index\.html$/, "").replace(/\.html$/, "");
    const modified = (await readFile(p, "utf8")).match(/"dateModified":\s*"(\d{4}-\d{2}-\d{2})"/)?.[1];
    return { url, modified };
  }),
);
entries.sort((a, b) => a.url.localeCompare(b.url));

// The demo video, listed on the home page so it can appear in video results.
const VIDEO = `
    <video:video>
      <video:thumbnail_loc>${SITE_URL}/assets/video/hunch-demo-poster.jpg</video:thumbnail_loc>
      <video:title>Hunch in 80 seconds: AI file search for Windows</video:title>
      <video:description>Searching by meaning and by keyword, reading text in photos and scans, finding recordings, and turning on AI search with one click.</video:description>
      <video:content_loc>${SITE_URL}/assets/video/hunch-demo.mp4</video:content_loc>
      <video:duration>82</video:duration>
      <video:publication_date>2026-12-10</video:publication_date>
      <video:family_friendly>yes</video:family_friendly>
    </video:video>`;

await writeFile(
  "dist/sitemap.xml",
  `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:video="http://www.google.com/schemas/sitemap-video/1.1">
${entries
  .map(({ url, modified }) => {
    const lastmod = modified ? `<lastmod>${modified}</lastmod>` : "";
    const video = url === "/" ? VIDEO + "\n  " : "";
    return `  <url><loc>${SITE_URL}${url}</loc>${lastmod}${video}</url>`;
  })
  .join("\n")}
</urlset>
`,
);

console.log(`Built ${pages.length} pages for ${SITE_URL}`);
console.log(`Latest release: ${latest ? latest.tag_name : "none"} · changelog: ${changelogSource ? "loaded" : "unavailable"}`);
if (isProduction && !changelogSource) console.warn("warning: production build without a changelog");
