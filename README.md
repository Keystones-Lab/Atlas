# Hunch

Find the file you half remember. Hunch searches inside the documents, PDFs, slides, photos and recordings on your Windows PC, by what they mean and by the exact words in them. It runs entirely on your computer, using Google's EmbeddingGemma 2. Free and open source (Apache 2.0).

**[Download for Windows](https://github.com/Keystones-Lab/hunch/releases/latest)** · **Website:** [hunch.ayushhh.me](https://hunch.ayushhh.me) · [Guides](https://hunch.ayushhh.me/#guides) · [Changelog](https://hunch.ayushhh.me/changelog)

Hunch used to be called Atlas. Existing indexes are imported automatically on first launch.

---

## What problem does it solve?

Most of us keep important things in Documents, Desktop, Downloads, or OneDrive — notes, PDFs, presentations, code, and random files. Windows search often only helps if you remember the **file name**. Hunch goes further: it looks **inside** your files, so you can search by the words you actually remember.

It also quietly keeps track of which app and window you’re using, so you can glance back at what you were focused on, and shows simple live info about how busy your computer is.

---

## What can Hunch do?

### Observe
- See which app and window you are using **right now**
- Browse a scrollable **focus history** of recent app and window switches

### Remember
- Index the folders you choose. It starts with **Documents**, **Desktop**, **Downloads**, **OneDrive**, **Pictures**, **Music** and **Videos**; add any folder or drive (such as `D:\`) and skip folders by name (`node_modules`) or path (`D:\Games`) in **Settings**
- Remember everyday file types such as text, PDFs, Word docs, PowerPoint decks, common code files, photos, recordings and videos
- Read the words in screenshots, photos of documents and scanned PDFs with the OCR built into Windows
- Stay up to date on its own: after the first index, Hunch watches your folders and indexes new, changed, renamed and deleted files within seconds. It also catches up on changes made while it was closed

### Find
- Search by a phrase you remember from *inside* a file, not just the name
- See helpful snippets so you know why a result matched
- Open the file from the result (and for PDFs, jump closer to the right page when Hunch knows it)

### Navigate
- Call up **Spotlight** from anywhere on your PC with a keyboard shortcut
- Preview a match before you open it
- Browse your indexed files in a simple **Library**

### Stay aware of your machine
- Live meters for **CPU**, **memory**, and **Disk C:**
- A quick view of the processes using the most CPU

---

## Turn on AI search

Hunch uses Google's EmbeddingGemma 2 for documents and media, run inside the app with ONNX Runtime. Keyword search works straight after install. To add AI search, choose **Turn on AI search** during first-run setup, in **Settings**, or from the status chip at the top right. Hunch downloads the model once (about 990 MB, from [onnx-community/embeddinggemma-2-ONNX](https://huggingface.co/onnx-community/embeddinggemma-2-ONNX), pinned to one revision and checked against SHA-256 hashes) to `%LOCALAPPDATA%\<app id>\models`. A stopped download resumes where it left off.

After that, everything runs on the PC with no internet connection and nothing else to install. The model loads in about three seconds when Hunch starts.

| Part | File | Size |
|---|---|---|
| Text model (search, documents) | `model_fp16.onnx` | 542 MB |
| Image encoder (pictures, video frames) | `vision_encoder_q4.onnx` | 109 MB |
| Audio encoder (recordings) | `audio_encoder_quantized.onnx` | 340 MB |

Vectors match the original PyTorch model (cosine similarity 0.99999 for text, 0.98 for pictures, 0.996 for audio), so indexes built by earlier versions keep working without re-indexing.

For development, set `HUNCH_MODEL_DIR` to a folder holding those files and `tokenizer.json` to skip the download. The accuracy tests compare with reference vectors from the Python pipeline:

```powershell
$env:HUNCH_MODEL_DIR = "C:\models\embeddinggemma-2-onnx"
cargo test --release --manifest-path src-tauri/Cargo.toml --lib -- --ignored
```

### How search works

Hunch runs two searches for every query and merges them:

| | Keyword search (SQLite FTS5, BM25) | Meaning search (EmbeddingGemma 2) |
|---|---|---|
| Finds | The exact words you typed: `ERR_4021`, `INV-2291`, `parse_config` | Passages that mean the same thing: *"fix a leaking sink"* finds *"replace the worn washer"* |
| Works on | Text | Text, images, audio and video |
| Needs | Nothing | The model, downloaded once |

The two ranked lists are combined with Reciprocal Rank Fusion, so a passage both methods agree on comes first. Keyword search is always on. Without the model, Hunch indexes files for keywords only and embeds them on a later update once AI search is on. Search compares your query with passages, slides, PDF text, text read from pictures and scanned PDF pages (up to 40 pages each), images, audio (WAV, FLAC, MP3, OGG, M4A; the first 30 seconds), and up to eight frames sampled across each video. Documents are indexed before media, so they are searchable sooner. Files larger than 80 MB are skipped.

Closing the dashboard keeps Hunch in the notification area, so Spotlight and the folder watcher keep working. Its tray menu has **Search**, **Open Hunch**, **Pause indexing**, **Settings** and **Quit Hunch**. When Hunch starts at sign-in, it starts in the tray.

## How do you use it?

1. **Open Hunch**
2. Click **Index this PC** and let it finish in the background — you can keep using the app while it works, and pause it from the tray. After that, Hunch keeps the index current on its own
3. Search from the **Find** tab, or open **Spotlight** anytime
4. Type a phrase you remember → pick a result → **Open** the file
5. Optionally check **Active window**, **Focus history**, **Library**, or the machine / process views when you want more context

### Spotlight shortcut

Try one of these (Hunch uses the first one that works on your PC):

- **Ctrl + Windows + Space**
- **Ctrl + Shift + Space**
- **Alt + Space**

Press **Esc** to close Spotlight. If no shortcut registers, choose **Search** in the tray menu.

---

## Who is it for?

Anyone who works with lots of files on a Windows PC — students, writers, developers, office workers — and wants a calmer way to:

- find “that document” without guessing folder names
- see what they were just focused on
- keep a light eye on how hard the machine is working

You don’t need to be technical to use it. If you can search Google, you can use Hunch.

---

## In short

Hunch is your personal map of what’s on your computer and what you’ve been doing with it — so finding things again feels natural, not like a scavenger hunt.

---

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to build Hunch, how the code is organised and what CI checks. A development build keeps its own empty index, so cloning and running the project never touches your own files' index or anyone else's data.

## License

[Apache 2.0](LICENSE)
