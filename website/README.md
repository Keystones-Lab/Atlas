# Hunch website

The marketing site for [Hunch](https://github.com/Keystones-Lab/hunch), the private AI file search app for Windows. It is plain HTML and CSS. A small build script fills in the download link, version and changelog from the app's GitHub repository.

```
src/          pages and assets; {{TOKENS}} are filled at build time
build.mjs     src/ → dist/, plus the generated changelog page and sitemap
vercel.json   clean URLs (/changelog, /privacy), caching and security headers
```

## Screenshots

`src/assets/screens/` holds real screenshots of the app, rendered from its React code with sample files. To refresh them after the UI changes, use the harness in the app repository, `scripts/screenshots/`.

## Run it locally

```bash
npm install
npm run preview        # builds, then serves dist/ at http://localhost:3000
```

## Deploy on Vercel

1. Push this folder to its own GitHub repository, with these files at the root.
2. On vercel.com: **Add New → Project**, then import that repository. `vercel.json` already sets the build command (`npm run build`) and the output folder (`dist`).
3. In **Settings → Environment Variables**, add any of these. All are optional.

| Variable | What it does |
|---|---|
| `GTM_ID` | Google Tag Manager container (`GTM-…`). Defaults to `GTM-N7TMFFBS`; set `off` to remove it. It loads on every page with Consent Mode v2, and the cookie banner grants `analytics_storage`. Add the GA4 tag inside GTM. |
| `GA_MEASUREMENT_ID` | Google Analytics 4 ID (`G-…`), loaded directly. Only used when GTM is off. |
| `GOOGLE_SITE_VERIFICATION` | The `content` value of Search Console's HTML-tag verification. |
| `MS_STORE_ID` | Microsoft Store product ID. Shows a "Get it from Microsoft" button once Hunch is live on the Store. |
| `SITE_URL` | Only needed to override the domain used in canonical links and the sitemap. By default it uses Vercel's production domain (your custom domain once you add one). |
| `GITHUB_TOKEN` | A read-only token. Only needed if builds hit GitHub's rate limit of 60 API calls an hour. |

4. **Domains:** add your custom domain. Canonical links and the sitemap switch to it on the next deploy.

## Keep it in sync with releases

The page content updates on every build:

- **The download button** links straight to the newest `Hunch_<version>_x64-setup.exe` on GitHub Releases. Until the first release exists, it links to the GitHub releases page.
- **`/changelog`** is generated from `CHANGELOG.md` on the app's `main` branch. Each version links to its GitHub release.

To rebuild automatically when a release is published:

1. Vercel → this project → **Settings → Git → Deploy Hooks**. Create a hook for the `main` branch and copy its URL.
2. In the **app** repository: **Settings → Secrets and variables → Actions**, add it as `VERCEL_DEPLOY_HOOK`. The app's `website-deploy.yml` workflow calls it whenever a release is published, edited or deleted.

## SEO checklist

1. **Google Search Console:** add the domain, verify it with `GOOGLE_SITE_VERIFICATION`, then submit `/sitemap.xml`.
2. **Bing Webmaster Tools:** import the site from Search Console. Bing also powers DuckDuckGo and ChatGPT search.
3. **GA4:** mark `download_click`, `store_click` and `github_click` as key events.

### Adding a page

Create `src/<name>.html`. It is served at `/<name>` and added to the sitemap automatically. Give it its own `<title>`, `<meta name="description">`, `<link rel="canonical" href="{{SITE_URL}}/<name>">` and Open Graph tags, copied from `src/semantic-vs-keyword-search.html`. Link to it from at least one existing page.

These pages are worth writing next, aimed at what people search for:

- "Windows Search not finding files" (fixes, then Hunch as the alternative)
- "How to search inside PDF files on Windows"
- "Everything vs Windows Search vs Hunch"
- "Search photos by description on Windows"
- "EmbeddingGemma tutorial: local semantic search in Rust and Python"

### Available tokens

`{{SITE_URL}}`, `{{GITHUB}}`, `{{DOWNLOAD_URL}}`, `{{DOWNLOAD_TEXT}}`, `{{VERSION_NOTE}}`, `{{STORE_BUTTON}}`, `{{SOFTWARE_VERSION_LD}}`, `{{SITE_VERIFICATION}}`, `{{GA_MEASUREMENT_ID}}`, `{{CHANGELOG}}`, `{{LATEST_CHANGES}}`, `{{BUILD_DATE}}`. If a page uses an unknown token, the build fails.
