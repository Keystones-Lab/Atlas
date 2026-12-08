# Atlas website

Static site, no build step. `.github/workflows/pages.yml` deploys this folder to GitHub Pages on every push to `main` that touches `website/`.

Preview locally:

```powershell
npx serve website
```

## One-time setup

1. **Turn on GitHub Pages.** Repository → Settings → Pages → Source: **GitHub Actions**. The site goes live at `https://ayuussshhh.github.io/Atlas_working/`.
2. **Google Analytics 4.** Create a property at analytics.google.com → Admin → Data streams → Web, and copy the Measurement ID (`G-…`). Paste it into `GA_MEASUREMENT_ID` in `assets/analytics.js`. Analytics loads only after a visitor accepts the cookie banner. Clicks on elements with `data-track` are sent as events: `download_click`, `github_click` and `star_click`. Mark them as key events in GA4 to track conversions.
3. **Google Search Console.** Add the site URL as a URL-prefix property and verify it. The easiest way is to paste the `<meta name="google-site-verification">` tag into the `<head>` of `index.html`. Then submit `sitemap.xml`.
4. **Bing Webmaster Tools.** Import the site from Search Console. Bing also powers DuckDuckGo and ChatGPT search.

## Using a custom domain

If you buy a domain such as `atlassearch.app`:

1. Add a `website/CNAME` file containing the domain, and point the DNS at GitHub Pages.
2. Replace `https://ayuussshhh.github.io/Atlas_working` with the new origin everywhere. Leave out the trailing slash, so the URLs that follow it keep their single `/`:
   ```bash
   grep -rl "ayuussshhh.github.io/Atlas_working" website | xargs sed -i "s#https://ayuussshhh.github.io/Atlas_working#https://atlassearch.app#g"
   ```
3. Replace `/Atlas_working/` with `/` in `404.html`.

## Adding a page

Each new page needs its own `<title>`, `<meta name="description">`, `<link rel="canonical">` and Open Graph tags. Copy them from `semantic-vs-keyword-search.html`, add the page to `sitemap.xml`, and link to it from at least one existing page.

Pages worth writing next, aimed at what people actually search for:

- "Windows Search not finding files" (fixes, then Atlas as the alternative)
- "How to search inside PDF files on Windows"
- "Everything vs Windows Search vs Atlas"
- "Search photos by description on Windows"
- "EmbeddingGemma tutorial: local semantic search in Rust and Python"
