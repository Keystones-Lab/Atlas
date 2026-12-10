# Hunch

Find the file you half remember. Hunch searches inside the documents, PDFs, slides, photos and recordings on your Windows PC, by what they mean and by the exact words in them. It runs entirely on your computer, using Google's EmbeddingGemma.

**Website:** [hunch.ayushhh.me](https://hunch.ayushhh.me) · [Guides](https://hunch.ayushhh.me/#guides) · [Changelog](https://hunch.ayushhh.me/changelog)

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
- Index common folders on your PC: **Documents**, **Desktop**, **Downloads**, **OneDrive**, **Pictures**, **Music**, and **Videos**
- Remember everyday file types such as text, PDFs, Word docs, PowerPoint decks, and common code files
- After the first scan, updates are smarter — Hunch mostly picks up **new or changed** files instead of starting from scratch every time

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

## Set up local semantic search on Windows

Hunch uses Google's EmbeddingGemma 2 for documents and media. Keyword search works straight after install. To add AI search, choose **Turn on AI search** in the app, either during first-run setup or from the status chip at the top right. Hunch then:

1. Finds Python 3.12 (3.11, 3.13 and 3.14 also work). If none is installed, it links to Python 3.12 in the Microsoft Store.
2. Creates a private environment in its data folder, `%LOCALAPPDATA%\com.keystoneslab.hunch\ai-runtime`, and installs the pinned packages from `src-tauri/embedding-requirements.txt`.
3. Downloads the model weights (about 1.5 GB) to the Hugging Face cache once, showing progress.

After that, inference runs on the PC and needs no internet connection. The model starts loading as soon as Hunch opens, so it is usually ready by the first search.

For development, create the environment yourself. Development builds detect the project's `.venv`:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r src-tauri/embedding-requirements.txt
npm run tauri dev
```

To use another interpreter, set the user environment variable `HUNCH_PYTHON` to its absolute path. It takes priority over the environment Hunch installs.

Choose **Update index** once after upgrading. Hunch imports the old catalog and focus history when it finds the previous database, then builds vectors for the files it can still read. You can browse the Library and search during conversion.

### How search works

Hunch runs two searches for every query and merges them:

| | Keyword search (SQLite FTS5, BM25) | Meaning search (EmbeddingGemma 2) |
|---|---|---|
| Finds | The exact words you typed: `ERR_4021`, `INV-2291`, `parse_config` | Passages that mean the same thing: *"fix a leaking sink"* finds *"replace the worn washer"* |
| Works on | Text | Text, images, audio and video |
| Needs | Nothing | The local Python runtime and model |

The two ranked lists are combined with Reciprocal Rank Fusion, so a passage both methods agree on comes first. Keyword search is always on. If Python or the model is missing, Hunch indexes files for keywords only and embeds them on a later **Update index** once the model is available. The model loads in the background at startup, and search uses it as soon as it is ready. Each later update re-embeds changed files. Search compares your query with passages, slides, PDF text, images, audio (WAV, FLAC, MP3, OGG), and up to eight frames sampled across each video. Image-only PDFs currently have a filename or extraction notice. Files larger than 80 MB are skipped.

Closing the dashboard minimizes it so Spotlight remains available. Restore it from the taskbar. Choose **Quit Hunch** in the dashboard to exit.

## How do you use it?

1. **Open Hunch**
2. Click **Index this PC** (later it may say **Update index**) and let it finish in the background — you can keep using the app while it works
3. Search from the **Find** tab, or open **Spotlight** anytime
4. Type a phrase you remember → pick a result → **Open** the file
5. Optionally check **Active window**, **Focus history**, **Library**, or the machine / process views when you want more context

### Spotlight shortcut

Try one of these (Hunch uses the first one that works on your PC):

- **Ctrl + Windows + Space**
- **Ctrl + Shift + Space**
- **Alt + Space**

Press **Esc** to close Spotlight. If no shortcut registers, use the **Spotlight** button inside Hunch.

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
