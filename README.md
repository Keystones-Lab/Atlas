# Atlas

**Observe · Remember · Find · Navigate**

Atlas is a desktop app for your Windows PC that helps you stay aware of what you’re working on, remember the files on your machine, and find them again in seconds — even when you only remember a phrase inside a document, not the file name.

If you’ve ever thought *“I know I wrote this somewhere…”* and then spent ages digging through folders, Atlas is built for that moment.

---

## What problem does it solve?

Most of us keep important things in Documents, Desktop, Downloads, or OneDrive — notes, PDFs, presentations, code, and random files. Windows search often only helps if you remember the **file name**. Atlas goes further: it looks **inside** your files, so you can search by the words you actually remember.

It also quietly keeps track of which app and window you’re using, so you can glance back at what you were focused on, and shows simple live info about how busy your computer is.

---

## What can Atlas do?

### Observe
- See which app and window you are using **right now**
- Browse a scrollable **focus history** of recent app and window switches

### Remember
- Index common folders on your PC: **Documents**, **Desktop**, **Downloads**, **OneDrive**, **Pictures**, **Music**, and **Videos**
- Remember everyday file types such as text, PDFs, Word docs, PowerPoint decks, and common code files
- After the first scan, updates are smarter — Atlas mostly picks up **new or changed** files instead of starting from scratch every time

### Find
- Search by a phrase you remember from *inside* a file — not just the name
- See helpful snippets so you know why a result matched
- Open the file from the result (and for PDFs, jump closer to the right page when Atlas knows it)

### Navigate
- Call up **Spotlight** from anywhere on your PC with a keyboard shortcut
- Preview a match before you open it
- Browse your indexed files in a simple **Library**

### Stay aware of your machine
- Live meters for **CPU**, **memory**, and **Disk C:**
- A quick view of the processes using the most CPU

---

## Set up local semantic search on Windows

Atlas uses Google's EmbeddingGemma 2 for documents and media. Install the Python runtime once from the repository root. These commands use PowerShell and Python 3.12.

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r src-tauri/embedding-requirements.txt
$env:ATLAS_PYTHON = (Resolve-Path .\.venv\Scripts\python.exe).Path
npm run tauri dev
```

For an installed copy, set the user environment variable `ATLAS_PYTHON` to that interpreter's absolute path before starting Atlas. Development builds detect the project's `.venv`. Installed builds fall back to `python` from PATH. The first index update downloads the model weights to the Hugging Face cache. Inference runs on the PC. To use a populated cache offline, set `HF_HUB_OFFLINE=1`.

Choose **Update index** once after upgrading. Atlas imports the old catalog and focus history when it finds the previous database, then builds vectors for the files it can still read. You can browse the Library and search during conversion.

### How search works

Atlas runs two searches for every query and merges them:

| | Keyword search (SQLite FTS5, BM25) | Meaning search (EmbeddingGemma 2) |
|---|---|---|
| Finds | The exact words you typed: `ERR_4021`, `INV-2291`, `parse_config` | Passages that mean the same thing: *"fix a leaking sink"* finds *"replace the worn washer"* |
| Works on | Text | Text, images, audio and video |
| Needs | Nothing | The local Python runtime and model |

The two ranked lists are combined with Reciprocal Rank Fusion, so a passage both methods agree on comes first. Keyword search is always on. If Python or the model is missing, Atlas indexes files for keywords only and embeds them on a later **Update index** once the model is available. The model loads in the background at startup, and search uses it as soon as it is ready. Each later update re-embeds changed files. Search compares your query with passages, slides, PDF text, images, audio (WAV, FLAC, MP3, OGG), and up to eight frames sampled across each video. Image-only PDFs currently have a filename or extraction notice. Files larger than 80 MB are skipped.

Closing the dashboard minimizes it so Spotlight remains available. Restore it from the taskbar. Choose **Quit Atlas** in the dashboard to exit.

## How do you use it?

1. **Open Atlas**
2. Click **Index this PC** (later it may say **Update index**) and let it finish in the background — you can keep using the app while it works
3. Search from the **Find** tab, or open **Spotlight** anytime
4. Type a phrase you remember → pick a result → **Open** the file
5. Optionally check **Active window**, **Focus history**, **Library**, or the machine / process views when you want more context

### Spotlight shortcut

Try one of these (Atlas uses the first one that works on your PC):

- **Ctrl + Windows + Space**
- **Ctrl + Shift + Space**
- **Alt + Space**

Press **Esc** to close Spotlight. If no shortcut registers, use the **Spotlight** button inside Atlas.

---

## Who is it for?

Anyone who works with lots of files on a Windows PC — students, writers, developers, office workers — and wants a calmer way to:

- find “that document” without guessing folder names
- see what they were just focused on
- keep a light eye on how hard the machine is working

You don’t need to be technical to use it. If you can search Google, you can use Atlas.

---

## In short

Atlas is your personal map of what’s on your computer and what you’ve been doing with it — so finding things again feels natural, not like a scavenger hunt.
