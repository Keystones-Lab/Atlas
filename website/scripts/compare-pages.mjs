// Generates the comparison pages (best-file-search-software-windows and the
// hunch-vs-* pages) into src/. Edit the data here, then run:
//   node scripts/compare-pages.mjs
// and commit the HTML it writes.
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const out = process.argv[2] ?? "src";
const DATE = "2026-12-10";
const DATE_TEXT = "10 December 2026";

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const strip = (s) => s.replace(/<[^>]+>/g, "");

function table(head, rows, wide = false) {
  return `<div class="table-scroll${wide ? " table-wide" : ""}">
        <table class="compare">
          <thead><tr>${head.map((h) => `<th>${h}</th>`).join("")}</tr></thead>
          <tbody>
${rows.map((r) => `            <tr${/Hunch/.test(r[0]) ? ' class="hl"' : ""}>${r.map((c) => `<td>${c}</td>`).join("")}</tr>`).join("\n")}
          </tbody>
        </table>
      </div>`;
}

function page({ slug, title, h1, description, lead, body, faq }) {
  const url = `{{SITE_URL}}/${slug}`;
  const ld = {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "TechArticle",
        headline: h1,
        description,
        datePublished: DATE,
        dateModified: DATE,
        author: { "@type": "Organization", name: "Hunch contributors", url: "{{SITE_URL}}/" },
        publisher: { "@id": "{{SITE_URL}}/#org" },
        image: "{{SITE_URL}}/assets/og.png",
        mainEntityOfPage: url,
        about: { "@id": "{{SITE_URL}}/#app" },
      },
      {
        "@type": "FAQPage",
        mainEntity: faq.map(([q, a]) => ({ "@type": "Question", name: q, acceptedAnswer: { "@type": "Answer", text: strip(a) } })),
      },
      {
        "@type": "BreadcrumbList",
        itemListElement: [
          { "@type": "ListItem", position: 1, name: "Hunch", item: "{{SITE_URL}}/" },
          { "@type": "ListItem", position: 2, name: "Compare", item: "{{SITE_URL}}/best-file-search-software-windows" },
          { "@type": "ListItem", position: 3, name: h1, item: url },
        ],
      },
    ],
  };
  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  {{GOOGLE_TAG}}
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${esc(title)}</title>
  <meta name="description" content="${esc(description)}">
  <link rel="canonical" href="${url}">
  <meta name="theme-color" content="#ffffff">
  {{SITE_VERIFICATION}}
  <link rel="icon" href="/assets/hunch.svg" type="image/svg+xml">
  <meta property="og:type" content="article">
  <meta property="og:site_name" content="Hunch">
  <meta property="og:title" content="${esc(h1)}">
  <meta property="og:description" content="${esc(description)}">
  <meta property="og:url" content="${url}">
  <meta property="og:image" content="{{SITE_URL}}/assets/og.png">
  <meta name="twitter:card" content="summary_large_image">
  <link rel="preload" href="/assets/fonts/geist-latin.woff2" as="font" type="font/woff2" crossorigin>
  <link rel="stylesheet" href="/assets/site.css">
  <script src="/assets/analytics.js" defer></script>
  <script type="application/ld+json">
${JSON.stringify(ld, null, 2)}
  </script>
</head>
<body>
  <header class="nav">
    <div class="container">
      <a class="logo" href="/"><img src="/assets/hunch.svg" alt="" width="28" height="28">Hunch</a>
      <nav class="nav-links" aria-label="Main">
        <a class="hide-sm" href="/#demo">Demo</a>
        <a class="hide-sm" href="/best-file-search-software-windows">Compare</a>
        <a class="hide-sm" href="/changelog">Changelog</a>
        <a class="hide-sm" href="{{GITHUB}}" data-track="github_click">GitHub</a>
        <a class="button button-primary button-small" href="{{DOWNLOAD_URL}}" data-track="download_click">Download</a>
      </nav>
    </div>
  </header>

  <main class="page">
    <article class="narrow prose">
      <p class="crumbs"><a href="/">Hunch</a> / <a href="/best-file-search-software-windows">Compare</a></p>
      <h1>${h1}</h1>
      <p class="date">Updated ${DATE_TEXT}</p>
      <p class="lead">${lead}</p>
      <p class="note">Written by the people who make Hunch. We've tried to be fair: each tool is good at something, and we say where another tool is the better pick. Prices change, so check each vendor's site before you buy.</p>
${body}
      <h2>Questions</h2>
${faq.map(([q, a]) => `      <h3>${q}</h3>\n      <p>${a}</p>`).join("\n")}

      <h2>Try Hunch</h2>
      <p>Hunch is free and open source for Windows 10 and 11. Pick your folders once, then press <kbd>Ctrl</kbd> + <kbd>Win</kbd> + <kbd>Space</kbd> and type what you remember. <a href="/#demo">Watch the 80-second demo</a>.</p>
      <div class="cta-row">
        <a class="button button-primary" href="{{DOWNLOAD_URL}}" data-track="download_click">{{DOWNLOAD_TEXT}}</a>
        {{STORE_BUTTON}}
        <a class="button button-secondary" href="{{GITHUB}}" data-track="star_click">Star on GitHub</a>
      </div>

      <h2>More comparisons</h2>
      <ul>
${COMPARISONS.filter(([s]) => s !== slug).map(([s, t]) => `        <li><a href="/${s}">${t}</a></li>`).join("\n")}
      </ul>
    </article>
  </main>

  <footer class="footer">
    <div class="container">
      <a class="logo" href="/"><img src="/assets/hunch.svg" alt="" width="24" height="24">Hunch</a>
      <nav aria-label="Footer">
        <a href="/changelog">Changelog</a>
        <a href="/best-file-search-software-windows">Best file search tools</a>
        <a href="/semantic-vs-keyword-search">How search works</a>
        <a href="/windows-search-not-finding-files">Fix Windows Search</a>
        <a href="/search-inside-pdf-files-windows">Search inside PDFs</a>
        <a href="/hunch-vs-everything-vs-windows-search">Hunch vs Everything</a>
        <a href="/privacy">Privacy</a>
        <a href="{{GITHUB}}">GitHub</a>
        <a href="{{GITHUB}}/issues">Report a bug</a>
      </nav>
    </div>
  </footer>
</body>
</html>
`;
}

const COMPARISONS = [
  ["best-file-search-software-windows", "The best file search software for Windows"],
  ["hunch-vs-everything-vs-windows-search", "Hunch vs Everything vs Windows Search"],
  ["hunch-vs-anytxt-searcher", "Hunch vs AnyTXT Searcher"],
  ["hunch-vs-copernic-desktop-search", "Hunch vs Copernic Desktop Search"],
  ["hunch-vs-docfetcher-vs-recoll", "Hunch vs DocFetcher vs Recoll"],
  ["semantic-search-windows-without-copilot-pc", "Semantic search on Windows without a Copilot+ PC"],
];

const Y = "<strong>Yes</strong>";
const pages = [];

// ---------------------------------------------------------------- Roundup
pages.push({
  slug: "best-file-search-software-windows",
  title: "The Best File Search Software for Windows in 2026 (Compared) | Hunch",
  h1: "The best file search software for Windows in 2026",
  description:
    "Everything, Windows Search, Listary, Fluent Search, AnyTXT, Copernic, DocFetcher, Recoll, Agent Ransack, X1 and Hunch compared: what each finds, price, OCR and AI search.",
  lead: "Eleven Windows search tools, compared on what actually matters: can it find a file by its name, by the words inside it, or by what it is about? And does it cost money or send your files anywhere?",
  body: `
      <h2>The short answer</h2>
      <ul>
        <li><strong>You know the file name:</strong> <a href="/hunch-vs-everything-vs-windows-search">Everything</a>. Nothing is faster.</li>
        <li><strong>You want a launcher for apps, files and settings:</strong> Listary or Fluent Search.</li>
        <li><strong>You remember exact words inside a document:</strong> <a href="/hunch-vs-anytxt-searcher">AnyTXT Searcher</a>, <a href="/hunch-vs-docfetcher-vs-recoll">DocFetcher or Recoll</a>, Agent Ransack, or Hunch.</li>
        <li><strong>You remember what it was about, not the words:</strong> Hunch, or Windows Search on a <a href="/semantic-search-windows-without-copilot-pc">Copilot+ PC</a>.</li>
        <li><strong>You need Outlook email search at work:</strong> X1 Search or Copernic.</li>
      </ul>

      <h2>Comparison table</h2>
      ${table(
        ["Tool", "Best for", "Inside files", "By meaning (AI)", "Text in images (OCR)", "Price", "Open source"],
        [
          ["<strong>Hunch</strong>", "Finding a file you can only describe", Y, `${Y}, offline, any PC`, `${Y}, Windows OCR`, "Free", `${Y}, Apache 2.0`],
          ["Everything (voidtools)", "Instant file-name search", "1.5 adds content indexing", "No", "No", "Free", "No"],
          ["Windows Search", "Apps, settings, indexed folders", "Yes, when indexed", "Copilot+ PCs only", "No", "Built in", "No"],
          ["Listary", "Explorer and Open/Save dialogs", "No", "No", "No", "Free, paid Pro", "No"],
          ["Fluent Search", "Keyboard launcher for everything", "Limited", "No", "No", "Free", "No"],
          ["AnyTXT Searcher", "Free full-text search", Y, "No", Y, "Free", "No"],
          ["Copernic Desktop Search", "Documents and email at work", Y, "No", "No", "Paid subscription", "No"],
          ["DocFetcher", "Portable full-text search", Y, "No", "No", "Free, paid Pro", "Yes (free edition)"],
          ["Recoll", "Power users, query language", Y, "No", "Optional, with setup", "Windows build may cost a small fee", "Yes, GPL"],
          ["Agent Ransack / FileLocator Pro", "Regex and one-off deep searches", "Yes, reads files at search time", "No", "No", "Free / paid Pro", "No"],
          ["X1 Search", "Business email and files", Y, "No", "No", "Paid, about $79 a year", "No"],
        ],
        true,
      )}
      <p>"By meaning" means a search for <em>leaking sink</em> can find a note that says <em>replace the worn washer</em>, without sharing a word. See <a href="/semantic-vs-keyword-search">semantic vs keyword search</a>.</p>

      <h2>Hunch</h2>
      <p>Hunch is built for the moment you remember what was <em>in</em> a file, or what it was about, but not its name. Every search runs two ways at once: exact keywords (so invoice numbers and error codes match character for character) and meaning, using Google's EmbeddingGemma model running on your PC. It reads documents, PDFs and slides, the text in screenshots, photos and scanned PDFs, and finds photos, voice notes and videos by what is in them. It keeps up with changes as you work, runs offline, and is free and open source.</p>
      <p><strong>Choose it if</strong> you often search for "that thing about…". <strong>Skip it if</strong> you only ever search by file name; Everything is lighter for that.</p>

      <h2>Everything</h2>
      <p>Everything by voidtools reads the NTFS file table directly, so it lists every file name on a drive almost instantly and updates live. Version 1.5 adds optional content indexing kept in memory for common document types. It doesn't understand meaning or look inside images.</p>
      <p><strong>Choose it if</strong> you know part of the name. Many people run it alongside Hunch.</p>

      <h2>Windows Search</h2>
      <p>Built in, finds apps and settings, and searches inside files in indexed folders once set up. On Copilot+ PCs, Microsoft has added semantic indexing so you can describe documents and photos; on other PCs it matches the words you type. If it misses files, see <a href="/windows-search-not-finding-files">how to fix Windows Search</a>.</p>

      <h2>Listary and Fluent Search</h2>
      <p>Both are launchers: press a key, type a few letters, open an app, file or folder. Listary is strongest inside File Explorer and Open/Save dialogs; Fluent Search also reaches browser tabs and in-app content. Neither is designed to find a document by what is written in it.</p>

      <h2>AnyTXT Searcher</h2>
      <p>A free full-text search engine with a fast index and built-in OCR for images and scanned PDFs. It matches words, not meaning, and it isn't open source. <a href="/hunch-vs-anytxt-searcher">Hunch vs AnyTXT Searcher</a>.</p>

      <h2>Copernic Desktop Search</h2>
      <p>A long-running commercial tool that indexes documents, email and cloud storage, sold as a subscription. Keyword search only. <a href="/hunch-vs-copernic-desktop-search">Hunch vs Copernic</a>.</p>

      <h2>DocFetcher and Recoll</h2>
      <p>Two open-source full-text search tools. DocFetcher is portable and Java-based, with a paid Pro edition; Recoll is a powerful Xapian-based engine with a rich query language, best known on Linux. <a href="/hunch-vs-docfetcher-vs-recoll">Hunch vs DocFetcher vs Recoll</a>.</p>

      <h2>Agent Ransack and FileLocator Pro</h2>
      <p>Mythicsoft's tools search file contents with regular expressions and Boolean queries. Agent Ransack is free and reads files at search time, which is thorough but slow on large folders; FileLocator Pro adds archives, email and indexing.</p>

      <h2>X1 Search</h2>
      <p>An enterprise-grade search for Outlook email, attachments and files, priced per user per year. A good fit for heavy email users at work; more than most people need at home.</p>

      <h2>How we compared</h2>
      <p>We looked at each tool's own documentation and listings in December 2026, and tested the free ones where we could. If something here is out of date, <a href="{{GITHUB}}/issues">tell us on GitHub</a> and we'll fix it.</p>`,
  faq: [
    ["What is the best free file search for Windows 11?", "For file names, Everything. For exact words inside documents, AnyTXT Searcher or Hunch. For finding a file by describing it, Hunch, which is free, open source and runs offline on any PC."],
    ["Which Windows search tool can search by meaning?", "Hunch does on any Windows 10 or 11 PC, using an AI model that runs on the PC. Windows Search does on Copilot+ PCs. The other tools here match the words you type."],
    ["Which file search tools can read text in screenshots and scanned PDFs?", "Hunch (with the OCR built into Windows) and AnyTXT Searcher have it built in. Recoll can with extra setup."],
    ["Do any of these send my files to the cloud?", "None of the tools in this list need to upload your files to search them. Hunch, Everything, AnyTXT, DocFetcher and Recoll all index on your PC."],
  ],
});

// ---------------------------------------------------------------- AnyTXT
pages.push({
  slug: "hunch-vs-anytxt-searcher",
  title: "Hunch vs AnyTXT Searcher: Free Full-Text Search for Windows | Hunch",
  h1: "Hunch vs AnyTXT Searcher",
  description:
    "AnyTXT Searcher and Hunch both search inside your files on Windows for free, with OCR. The difference: Hunch also understands meaning and finds photos and recordings.",
  lead: "Both are free, both index the text inside your documents on your own PC, and both read text in images. The difference is what happens when you don't remember the exact words.",
  body: `
      <h2>The short answer</h2>
      <p><strong>AnyTXT Searcher</strong> is a fast, free full-text search engine: type words that appear in a document and it finds them. <strong>Hunch</strong> does that too, and also searches by meaning, so a description of the file works even when it shares no words with it. Hunch is open source; AnyTXT is not.</p>

      <h2>Comparison</h2>
      ${table(
        ["", "AnyTXT Searcher", "Hunch"],
        [
          ["Exact words inside documents", Y, Y],
          ["Search by meaning (describe the file)", "No", `${Y}, AI model on your PC`],
          ["Text in images and scanned PDFs (OCR)", Y, `${Y}, with Windows OCR`],
          ["Find photos by what is in them", "Only text in them", Y],
          ["Audio and video", "No", `${Y}, by what is in them`],
          ["Office formats", "Word, Excel, PowerPoint and many more", "Word, PowerPoint, PDF, text, code (no Excel yet)"],
          ["Keeps up with changes", Y, `${Y}, within seconds`],
          ["Open from any app", "Hotkey", "<kbd>Ctrl</kbd> + <kbd>Win</kbd> + <kbd>Space</kbd>"],
          ["Price", "Free (some extras unlocked by sharing)", "Free, no paid tier"],
          ["Open source", "No", `${Y}, Apache 2.0`],
          ["Platforms", "Windows, Linux", "Windows 10 and 11"],
        ],
      )}

      <h2>When AnyTXT is the better pick</h2>
      <p>If you mostly search spreadsheets, e-books or unusual document formats by exact words, AnyTXT covers more formats today, and it runs on Linux as well.</p>

      <h2>When Hunch is the better pick</h2>
      <p>When you remember the idea but not the wording: "the letter about the rent increase", "notes from the call about the roof". Keyword search can't find those unless you guess the right word; Hunch's meaning search can. It also finds photos, voice notes and videos by what is in them, and because it is open source you can check exactly what it does with your files.</p>`,
  faq: [
    ["Is AnyTXT Searcher free?", "Yes, its full-text search is free. Some advanced features have been tied to sharing the app. Hunch is free with no paid tier and no conditions."],
    ["Does AnyTXT Searcher have AI or semantic search?", "No. It matches the words you type. Hunch adds search by meaning with a model that runs offline on your PC."],
    ["Can I use both?", "Yes. They index separately and don't conflict."],
  ],
});

// ---------------------------------------------------------------- Copernic
pages.push({
  slug: "hunch-vs-copernic-desktop-search",
  title: "Hunch vs Copernic Desktop Search: A Free Alternative | Hunch",
  h1: "Hunch vs Copernic Desktop Search",
  description:
    "Copernic Desktop Search is a paid subscription for searching documents and email. Hunch is a free, open-source alternative that also searches by meaning, photos and recordings.",
  lead: "Copernic has indexed Windows desktops for years, and it's a solid choice for searching Outlook email at work. If you're looking for a free alternative for your own files, here's how Hunch compares.",
  body: `
      <h2>Comparison</h2>
      ${table(
        ["", "Copernic Desktop Search", "Hunch"],
        [
          ["Search inside documents", Y, Y],
          ["Outlook email and attachments", Y, "No"],
          ["Search by meaning (describe the file)", "No", `${Y}, offline`],
          ["Text in screenshots and scanned PDFs", "No", Y],
          ["Photos, audio and video by content", "No", Y],
          ["Cloud drives", "Yes", "Synced folders such as OneDrive"],
          ["Price", "Paid subscription, with a trial", "Free"],
          ["Open source", "No", `${Y}, Apache 2.0`],
        ],
      )}

      <h2>When Copernic is the better pick</h2>
      <p>If most of what you search lives in Outlook, or your company needs a supported commercial product, Copernic covers email and attachments, which Hunch doesn't yet.</p>

      <h2>When Hunch is the better pick</h2>
      <p>For your own documents, PDFs, screenshots and recordings, Hunch costs nothing, needs no account, and understands what you mean as well as the words you type.</p>`,
  faq: [
    ["Is there a free alternative to Copernic Desktop Search?", "Yes. Hunch is free and open source, and searches inside documents, PDFs, slides, screenshots, photos and recordings on Windows 10 and 11. AnyTXT Searcher and DocFetcher are free keyword alternatives."],
    ["Does Hunch search Outlook email?", "Not yet. Copernic and X1 Search are better choices if email is what you search most."],
  ],
});

// ---------------------------------------------------------------- DocFetcher / Recoll
pages.push({
  slug: "hunch-vs-docfetcher-vs-recoll",
  title: "Hunch vs DocFetcher vs Recoll: Open-Source Desktop Search | Hunch",
  h1: "Hunch vs DocFetcher vs Recoll",
  description:
    "Three open-source ways to search inside your files. DocFetcher and Recoll match keywords; Hunch adds AI search by meaning, OCR and media, and is built for Windows.",
  lead: "If you want desktop search you can inspect and trust, these are the three open-source options people compare. All three index on your own computer.",
  body: `
      <h2>Comparison</h2>
      ${table(
        ["", "DocFetcher", "Recoll", "Hunch"],
        [
          ["Search inside documents", Y, Y, Y],
          ["Search by meaning", "No", "No", `${Y}, offline`],
          ["Query language (Boolean, phrases)", Y, `${Y}, very rich`, "Plain words and phrases"],
          ["Text in images (OCR)", "No", "Optional, with setup", `${Y}, built in`],
          ["Photos, audio and video by content", "No", "No", Y],
          ["Updates as files change", "Yes", "Yes", `${Y}, within seconds`],
          ["Built for", "Windows, macOS, Linux (Java)", "Linux first; Windows build", "Windows 10 and 11"],
          ["Price", "Free; Pro is paid", "Free; Windows build may cost a small fee", "Free"],
          ["Licence", "Eclipse Public Licence", "GPL", "Apache 2.0"],
        ],
      )}

      <h2>When DocFetcher or Recoll is the better pick</h2>
      <p>If you work across Linux and macOS, or want precise Boolean queries over a large archive, Recoll's query language is hard to beat, and DocFetcher runs from a USB stick.</p>

      <h2>When Hunch is the better pick</h2>
      <p>On Windows, when you want it to just work: pick folders, press a shortcut, describe what you're after. Hunch adds meaning search and reads screenshots, scans and recordings, without setting up extra tools.</p>`,
  faq: [
    ["What is the best open-source desktop search for Windows?", "For keyword search with a powerful query language, Recoll. For a portable keyword tool, DocFetcher. For searching by meaning as well as keywords, including screenshots and recordings, Hunch."],
    ["Does DocFetcher have OCR?", "The free DocFetcher indexes text that is already in documents; it doesn't read text in images. Hunch reads images and scanned PDFs with the OCR built into Windows."],
  ],
});

// ---------------------------------------------------------------- Copilot+ semantic search
pages.push({
  slug: "semantic-search-windows-without-copilot-pc",
  title: "Semantic Search on Windows 11 Without a Copilot+ PC | Hunch",
  h1: "Semantic search on Windows without a Copilot+ PC",
  description:
    "Windows 11's new AI search only works on Copilot+ PCs. Here's how to search your files by meaning on any Windows 10 or 11 PC, offline and free.",
  lead: "Microsoft's improved Windows Search lets you describe a file or photo instead of remembering its name, but only on Copilot+ PCs with a neural processor. Here's what it does, and how to get the same kind of search on the PC you already have.",
  body: `
      <h2>What Windows semantic search is</h2>
      <p>On Copilot+ PCs, Windows builds a semantic index next to its usual one. That lets File Explorer and the taskbar search match related ideas, not only the words you type, and find photos from a description such as "dog on the beach". Microsoft says this index stays on the PC.</p>

      <h2>Why most PCs don't have it</h2>
      <p>It needs a Copilot+ PC: a recent laptop with a neural processing unit. Most Windows 10 and 11 PCs, including many new ones, don't qualify, and it doesn't come to Windows 10 at all.</p>

      <h2>How to get it on any PC</h2>
      <p>Hunch runs a semantic search model, Google's EmbeddingGemma, on your PC's processor. No NPU, no account and no cloud.</p>
      <ol>
        <li>Install Hunch and pick the folders it should read.</li>
        <li>Click <strong>Turn on AI search</strong>. The model downloads once, about 990 MB, then works offline.</li>
        <li>Press <kbd>Ctrl</kbd> + <kbd>Win</kbd> + <kbd>Space</kbd> anywhere and describe what you're looking for.</li>
      </ol>

      <h2>Comparison</h2>
      ${table(
        ["", "Windows semantic search", "Hunch"],
        [
          ["Works on", "Copilot+ PCs", "Any 64-bit Windows 10 or 11 PC"],
          ["Describe documents", "Yes", "Yes"],
          ["Describe photos", "Yes", "Yes"],
          ["Text in screenshots and scans", "Not documented", "Yes, Windows OCR"],
          ["Voice notes and videos", "No", "Yes"],
          ["Exact keywords ranked together with meaning", "Separate results", "Yes, one ranked list"],
          ["Runs on your PC", "Yes", "Yes"],
          ["Price", "Comes with the PC", "Free, open source"],
        ],
      )}`,
  faq: [
    ["Can I get Windows 11 semantic search without a Copilot+ PC?", "Not from Windows itself; Microsoft limits it to Copilot+ PCs. Hunch gives you search by meaning on any 64-bit Windows 10 or 11 PC, offline and free."],
    ["Does semantic search need the internet?", "Hunch needs the internet once, to download its model. After that, search works offline."],
    ["Will Hunch slow my PC down?", "Indexing happens in the background and can be paused from the tray. Searching is quick once files are indexed."],
  ],
});

for (const p of pages) writeFileSync(join(out, `${p.slug}.html`), page(p));
console.log(`wrote ${pages.length} pages`);
