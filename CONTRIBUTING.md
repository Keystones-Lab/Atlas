# Contributing to Hunch

Thanks for helping. Hunch is a Tauri 2 app: a Rust backend in `src-tauri/`, a React + TypeScript frontend in `src/`, and a small Python worker that runs EmbeddingGemma for meaning search.

## Get it running

You need Node 22, the Rust stable toolchain, and the [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/).

```powershell
npm install
npm run tauri dev
```

Keyword search works with that alone. For meaning search, also install Python 3.12 and the model runtime (see the [README](README.md#set-up-local-semantic-search-on-windows)).

## Before you open a pull request

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npx tsc --noEmit
```

Tests that need the real model are marked `#[ignore]`. If you change the embedding path, run them too:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
.\.venv\Scripts\python.exe src-tauri/tests/embedding_smoke.py
```

## Branches

- `main` is always releasable.
- Work on a feature branch (`embeddings`, `website`, `fix/pdf-pages`, and so on) and open a pull request into `main`.
- Add a line under **Unreleased** in `CHANGELOG.md` for anything users will notice.

## Releasing

1. `node scripts/release.mjs 0.2.0` bumps every version number and turns **Unreleased** in the changelog into `0.2.0`.
2. Commit, then `git tag v0.2.0 && git push origin main v0.2.0`.
3. The Release workflow builds the installers and creates a **draft** GitHub release, using the changelog section as its notes. Install it on a clean PC, then click **Publish**.
4. Publishing rebuilds the website, so the download button and changelog page update. See `docs/MICROSOFT_STORE.md` for the Store submission.

## Good first issues

Look for the `good first issue` label. Some areas where help is especially welcome:

- OCR for scanned, image-only PDFs
- More file types (`.xlsx`, `.epub`, `.odt`)
- Bundling the Python runtime so meaning search works without setup
- macOS and Linux support

## Ground rules

Be kind and assume good intent. Hunch promises that users' files never leave their PC: changes that send file contents, paths or searches over the network will not be merged.
