# Contributing to Hunch

Thanks for helping. Hunch is a Windows app built with [Tauri 2](https://tauri.app): a Rust backend in `src-tauri/` and a React + TypeScript frontend in `src/`. AI search runs Google's EmbeddingGemma 2 inside the app through [ONNX Runtime](https://onnxruntime.ai), so there is no Python or server to set up.

## Get it running

You need:

- Windows 10 or 11 (64-bit)
- [Node.js 22](https://nodejs.org)
- [Rust](https://rustup.rs) (stable)
- The [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/): the Microsoft C++ Build Tools and WebView2 (already on Windows 11)

```powershell
git clone https://github.com/Keystones-Lab/hunch.git
cd hunch
npm install
npm run tauri dev
```

The first build takes a few minutes; later ones are quick. The app opens on first-run setup.

### Your development copy starts empty

A development build keeps its own data, separate from any Hunch you have installed:

| What | Where |
|---|---|
| Index, settings, focus history | `%LOCALAPPDATA%\com.keystoneslab.hunch\dev\hunch.db` |
| AI model (shared with an installed Hunch, holds no personal data) | `%LOCALAPPDATA%\com.keystoneslab.hunch\models\` |

Nothing from the repository is personal: there is no database, index or model in git, and a development build never imports data from an installed Hunch. Its **Start Hunch when I sign in** entry is called `Hunch Dev`, and it runs alongside an installed copy. To start over, close the app and delete the `dev` folder.

| Environment variable | Use |
|---|---|
| `HUNCH_DATA_DIR` | Keep the index somewhere else, for example a throwaway folder for testing. |
| `HUNCH_MODEL_DIR` | Use a model folder you already have instead of downloading. It holds `tokenizer.json` and an `onnx/` folder with the files listed in `src-tauri/src/embeddings/models.rs`. |

### AI search during development

Keyword search works straight away. For AI search, choose **Turn on AI search** in the app: it downloads about 990 MB once from Hugging Face.

## How the code is organised

```
src/                         React UI: dashboard (App.tsx), Spotlight window, Settings, onboarding
src-tauri/src/
  lib.rs                     Tauri commands, startup, windows, shortcut
  indexer.rs                 Finding files, extracting text, chunking, search (FTS5 + vectors, fused with RRF)
  embeddings/                EmbeddingGemma 2 on ONNX Runtime
    mod.rs                   Loading, text / image / audio / video vectors
    models.rs                Pinned model files, download with resume and SHA-256 checks
    preprocess.rs            Image patches and audio log-mel features (ported from transformers)
  winmedia.rs                Windows OCR, scanned PDF pages, video frames (WinRT)
  watcher.rs                 Folder watching, incremental updates
  settings.rs                Folders to read and skip, stored in the database
  tray.rs                    Notification-area icon and menu
  database.rs, activity.rs   SQLite schema and migrations, focus history
website/                     The website (plain HTML, deployed separately)
docs/guide/                  A longer walkthrough of the architecture
scripts/screenshots/         Renders the real UI with sample data, for screenshots and the demo video
scripts/video/               Scripts and records the demo video
```

### Website and demo video

The website is plain HTML in `website/src`, built by `website/build.mjs`. To preview it:

```powershell
cd website
npm install
$env:CHANGELOG_FILE = "../CHANGELOG.md"; node build.mjs
npx serve dist
```

The demo video is recorded from the real UI with sample data, so nothing from your own PC appears in it. It needs Microsoft Edge and [ffmpeg](https://ffmpeg.org) on your PATH:

```powershell
npx vite --port 1420     # in one terminal
node scripts/video/record.mjs out
```

It writes `hunch-demo.mp4`, `hunch-demo.webm` and a poster to `out/`. Copy them to `website/src/assets/video/`.

## Before you open a pull request

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npx tsc --noEmit
```

CI runs the same checks on every pull request.

Tests that need the model or sample media are marked `#[ignore]`. If you change the embedding or media code, run them with the model folder and the reference vectors from the Python pipeline:

```powershell
$env:HUNCH_MODEL_DIR = "C:\models\embeddinggemma-2-onnx"
cargo test --release --manifest-path src-tauri/Cargo.toml --lib -- --ignored
```

UI changes: include a screenshot in the pull request. `scripts/screenshots/README.md` shows how to render any screen with sample data, without indexing your own files.

## Branches and commits

- `main` is always releasable. Work on a branch (`fix/pdf-pages`, `feature/xlsx`) and open a pull request into `main`.
- Keep pull requests focused: one change, explained in the description.
- Add a line under **Unreleased** in `CHANGELOG.md` for anything users will notice, written for users rather than developers.

## Releasing

1. `node scripts/release.mjs 0.2.0` bumps every version number and turns **Unreleased** in the changelog into `0.2.0`.
2. Commit, then `git tag v0.2.0 && git push origin main v0.2.0`.
3. The Release workflow builds the installers and creates a **draft** GitHub release with the changelog section as its notes. Install it on a clean PC, then click **Publish**.
4. Publishing rebuilds the website, so the download button and changelog page update. See `docs/MICROSOFT_STORE.md` for the Store submission.

## Good first issues

Look for the `good first issue` label. Areas where help is especially welcome:

- More file types: `.xlsx`, `.epub`, `.odt`, `.rtf`
- Faster first index on laptops (batching, GPU through DirectML)
- Better snippets for long passages
- macOS and Linux support

## Ground rules

Be kind and assume good intent. Hunch promises that people's files never leave their PC: changes that send file contents, paths or searches over the network will not be merged. The only network use is downloading the model, from a pinned revision with checked hashes.
