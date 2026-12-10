# Roadmap

Where Hunch stands against other Windows search tools, and what would make it the obvious choice. The full public comparison is on the website: [The best file search software for Windows](https://hunch.ayushhh.me/best-file-search-software-windows).

## Where Hunch already leads

No other tool in the comparison has all of these together:

- **Search by meaning on any PC.** Windows only offers it on Copilot+ PCs; Everything, AnyTXT, Copernic, DocFetcher and Recoll match words only.
- **Keyword and meaning in one ranked list**, so codes and descriptions both work in the same box.
- **Photos, voice notes and videos found by what is in them**, not just their names.
- **Text in screenshots and scanned PDFs**, with the OCR built into Windows.
- **Free, open source, offline, no account.**

## Gaps, by priority

Each item names the tool that does it today, so we know what "good" looks like.

### Next release

1. **Excel and more formats** (`.xlsx`, `.xls`, `.odt`, `.ods`, `.rtf`, `.epub`, `.msg`/`.eml`). AnyTXT, Everything 1.5 and Copernic index spreadsheets; it's the most common "why didn't it find it?" gap.
2. **File-name search everywhere, instantly.** Everything lists every name on a drive at once. Hunch matches names only in indexed folders; reading the NTFS file table (or the USN journal) would cover whole drives.
3. **Filters in the search box:** type, date and folder (`type:pdf`, `after:2026-01`, `in:Documents`). Every power tool has them.
4. **Open-file actions:** open containing folder, copy path, and drag a result into another app.

### After that

5. **Explorer integration:** search from File Explorer and Open/Save dialogs, like Listary.
6. **Outlook and Thunderbird email**, the main reason people pay for Copernic and X1.
7. **Search inside archives** (`.zip`, `.7z`), like FileLocator Pro.
8. **Question answering over results:** a short answer with the passage it came from, using a small local model, kept optional and offline.
9. **Smaller AI download:** offer a quantized text model (about 200 MB) for laptops, with the full model as an upgrade.

### Trust and reach

10. **Signed installer and Microsoft Store listing**, so SmartScreen doesn't warn first-time users.
11. **Winget package** (`winget install Hunch`).
12. **Translations** of the app and website.
13. **Public benchmarks:** index speed, memory, and search quality on a shared sample set, compared with the tools above.

## How to help

Pick an item, open an issue saying you're on it, and see [CONTRIBUTING.md](../CONTRIBUTING.md). Items 1, 3 and 4 are good first contributions.
