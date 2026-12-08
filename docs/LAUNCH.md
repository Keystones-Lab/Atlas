# Hunch launch plan

The goal is GitHub stars, downloads and contributors. The plan follows three rules:

1. Show the moment that makes people say "oh": search "fix a leaking sink" and get a note that says "replace the worn washer".
2. Lead with **private, free, open source**. That is what developer communities share.
3. Launch in one focused week, not a trickle.

## Before launch (checklist)

- [ ] Merge `embeddings` and `launch-kit` into `main`
- [ ] Move the website into its own repository and deploy it on Vercel (see that repo's README); add the GA4 ID, Search Console and the sitemap
- [ ] Add the Vercel deploy hook as the `VERCEL_DEPLOY_HOOK` secret in this repo, so publishing a release refreshes the site
- [ ] `node scripts/release.mjs 0.2.0`, tag `v0.2.0`, check the draft release installs on a clean Windows PC, then publish it
- [ ] Submit to the Microsoft Store (`docs/MICROSOFT_STORE.md`); a Store listing builds trust and stops SmartScreen warnings
- [ ] README: put a GIF of the demo at the very top, plus the website link and a Download badge
- [ ] Repo settings: description, website URL, topics (`semantic-search`, `embeddinggemma`, `gemma`, `tauri`, `rust`, `windows`, `desktop-search`, `local-first`, `privacy`)
- [ ] Open 5–10 issues labelled `good first issue`
- [ ] Turn on GitHub Discussions
- [ ] Biggest adoption blocker: meaning search needs a manual Python setup. Bundling it, or adding an in-app "Download model" button, is the highest-impact feature before a big launch.

## The video

Record real screens with OBS at 1080p, then make a 16:9 version and a vertical 9:16 crop. Use real files, not mock-ups: people notice fakes.

### 30-second vertical (Shorts, Reels, TikTok, X)

| Time | On screen | Voice / caption |
|---|---|---|
| 0–3s | Messy Downloads folder, scrolling forever | "I know I saved it… somewhere." |
| 3–7s | Windows Search: "leaking sink" → no results | "Windows Search only matches words." |
| 7–14s | Press Ctrl+Win+Space, type "how do I fix a leaking sink" → **Home repairs.docx, page 2: "replace the worn washer"** | "Hunch searches by *meaning*." |
| 14–20s | Type "beach sunset" → a photo; "guitar riff" → a voice memo | "Photos. Audio. Video. Not just text." |
| 20–25s | Type `ERR_4021` → the exact log line, highlighted | "And exact matches when you need them." |
| 25–30s | Wi-Fi off icon, then the GitHub page | "100% on your PC. Free and open source. Link in bio." |

### 3-minute YouTube video: "I built a private AI search for Windows with Google's Gemma"

1. **Hook (0:00–0:15)**: the leaking-sink demo first, explanation after.
2. **The problem (0:15–0:40)**: Windows Search and file names.
3. **Demo (0:40–1:30)**: documents, PDFs jumping to the page, slides, images, video.
4. **How it works (1:30–2:30)**: EmbeddingGemma turns text and media into vectors; FTS5 handles exact words; Reciprocal Rank Fusion merges the two. Use the website's comparison table as the visual.
5. **Privacy (2:30–2:45)**: everything runs locally, with Wi-Fi off on screen.
6. **Call to action (2:45–3:00)**: "It's open source. Star it, try it, tell me what breaks."

Title ideas: "I made Windows Search actually useful (with Google's Gemma)", "Private AI file search that runs on your laptop", "Search your PC by meaning: free and open source".

## Where to post (launch week)

Post one channel per day so you can reply to every comment. Write each post in the community's own style and say plainly that you built it.

| Day | Channel | Angle |
|---|---|---|
| Mon | **Show HN**: "Show HN: Hunch – private semantic file search for Windows (EmbeddingGemma + SQLite FTS5)" | Technical: hybrid search, RRF, local model |
| Tue | r/LocalLLaMA | Running EmbeddingGemma locally for multimodal search |
| Wed | r/rust and r/tauri | Building it in Rust and Tauri |
| Thu | r/Windows11, r/software, r/opensource | "Windows Search alternative that understands meaning" |
| Fri | X / LinkedIn thread with the 30s video; tag @GoogleDeepMind and @googledevs (the Gemma team shares community projects) | Gemma showcase |
| Later | Product Hunt (Tuesday–Thursday), AlternativeTo listing (as an alternative to Everything / Windows Search), dev.to and Hashnode article re-using the website article | Long tail and SEO |

Also submit Hunch to the `awesome-tauri`, `awesome-rust`, `awesome-selfhosted`-style and `awesome-gemma` lists.

## What to measure

| Metric | Where |
|---|---|
| Visits and sources | GA4 → Acquisition |
| Download clicks (`download_click`) | GA4 → Events (mark as key event) |
| Installs | GitHub release asset download count |
| Stars, forks, issues | GitHub Insights → Traffic |
| Search impressions and queries | Search Console → Performance |

Review weekly. Write the next website article about whatever Search Console shows people are already searching for.
