# Changelog

All notable changes to Hunch are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Hunch uses [Semantic Versioning](https://semver.org/).

To release, run `node scripts/release.mjs <version>`. It turns **Unreleased** into that version with today's date. The Release workflow copies that section into the GitHub release, and the website's changelog page shows it.

## [Unreleased]

### Added
- **Turn on AI search with one click.** Hunch sets up its own private Python environment and downloads the model, with progress, so there is no terminal and no environment variable to set. If Python is missing, it links to Python 3.12 in the Microsoft Store.
- **First-run setup** that walks through what Hunch reads, turning on AI search and trying the search shortcut. Open it again from **Getting started**.
- **Start Hunch when you sign in**, minimized, so search is ready when you need it.
- A home screen with how many files Hunch remembers, whether AI search is on, and example searches to try.

### Changed
- The AI model starts loading as soon as Hunch opens, loads from the local cache without checking the internet, and warms up before its first search. The first search after startup is about five times faster.
- While the model loads, the status chip shows each step, with a percentage while it downloads.
- The search shortcut shown in the app is the one Windows actually registered, even when another app took Ctrl + Win + Space.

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
