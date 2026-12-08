# Contributing to Atlas

Thanks for helping. Atlas is a Tauri 2 app: a Rust backend in `src-tauri/`, a React + TypeScript frontend in `src/`, and a small Python worker that runs EmbeddingGemma for meaning search.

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
- Releases are cut by pushing a `v*` tag from `main`. The Release workflow builds the Windows installer as a draft release.

## Good first issues

Look for the `good first issue` label. Some areas where help is especially welcome:

- OCR for scanned, image-only PDFs
- More file types (`.xlsx`, `.epub`, `.odt`)
- Bundling the Python runtime so meaning search works without setup
- macOS and Linux support

## Ground rules

Be kind and assume good intent. Atlas promises that users' files never leave their PC: changes that send file contents, paths or searches over the network will not be merged.
