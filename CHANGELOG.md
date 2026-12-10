# Changelog

All notable changes to Hunch are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Hunch uses [Semantic Versioning](https://semver.org/).

To release, run `node scripts/release.mjs <version>`. It turns **Unreleased** into that version with today's date. The Release workflow copies that section into the GitHub release, and the website's changelog page shows it.

## [Unreleased]

### Added
- **Turn on AI search with one click, with nothing else to install.** The model now runs inside Hunch. It downloads once (about 990 MB, with progress), is checked before use, and picks up where it left off if the download stops.
- **Hunch keeps itself up to date.** It watches your folders and makes new, changed and renamed files searchable within seconds, forgets deleted ones, and catches up on changes made while it was closed.
- **Choose what Hunch reads.** In the new **Settings**, add any folder or drive (such as D:), remove folders, and skip folders by name (node_modules) or path (D:\Games).
- **Search the words in screenshots, photos of documents and scanned PDFs**, read with the OCR built into Windows, on your PC.
- **Hunch lives in the notification area.** Its menu has Search, Open Hunch, Pause indexing, Settings and Quit. Closing the window keeps the shortcut working.
- **Pause indexing** from the tray or Settings, and resume when it suits you.
- **First-run setup** that walks through which folders Hunch reads, turning on AI search and trying the search shortcut. Open it again from **Getting started**.
- **Start Hunch when you sign in.** It starts quietly in the tray, so search is ready when you need it.
- A home screen with how many files Hunch remembers, whether AI search is on, and example searches to try.

### Changed
- The AI model loads in about 3 seconds instead of about 45, and no longer needs Python. Files indexed by 0.1.4 keep their AI search; nothing is re-indexed.
- Documents are indexed before photos, recordings and videos, so they are searchable sooner.
- Reading video frames is about twice as fast.
- The search shortcut shown in the app is the one Windows actually registered, even when another app took Ctrl + Win + Space.
- Starting Hunch again brings up the copy that is already running.

### Removed
- The Python runtime for AI search, and the HUNCH_PYTHON setting.

## [0.1.4] - 2026-12-08

### Added
- **Search by meaning** with Google's EmbeddingGemma 2, running entirely on your PC. "How do I fix a leaking sink" now finds a note that says "replace the worn washer".
- **Hybrid search:** every query combines meaning search with exact keyword search, so names, error codes and invoice numbers still match word for word.
- Search inside **images, audio and video**, not just their file names.
- A status chip shows whether AI search is loading, on, or off.
- Indexing shows a real progress bar, with clear steps: looking through folders, starting the AI model, reading files.

### Changed
- The app is now called **Hunch** (it was Atlas), including the installer. Your existing index is imported on first launch.
- Your index is stored in your Windows app data folder instead of next to the app. An older index is imported on first launch.
- Results stay on screen while a new search runs, instead of flashing empty.
- Closing the dashboard minimizes it, so Spotlight keeps working. Use **Quit Hunch** to exit.

### Fixed
- Search keeps working with keyword results when the AI model is missing or still loading, instead of showing an error.

## [0.1.0] - 2026-09-11

First preview, built from source only.

### Added
- Index Documents, Desktop, Downloads, OneDrive, Pictures, Music and Videos.
- Search inside text, code, PDF, Word and PowerPoint files.
- **Spotlight**: a search bar over any app with Ctrl + Win + Space, with file previews.
- Open PDFs near the matching page.
- Focus history of the apps and windows you used.
- Live CPU, memory and disk meters, and the busiest processes.
