// Screenshot harness for the website: renders the real UI against sample data.
// See README.md in this folder.
import React from "react";
import ReactDOM from "react-dom/client";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

const params = new URLSearchParams(location.search);
const view = params.get("view") ?? "spotlight";
const query = params.get("q") ?? "";
// AI search state: ready, setup, loading, download or stopped.
const ai = params.get("ai") ?? "ready";
// Show first-run setup at this step (0 to 3); leave out for the dashboard.
const onboard = params.get("onboard");
const fresh = params.get("docs") === "0";
// Open Settings over the dashboard.
const showSettings = params.get("settings") === "1";
if (onboard === null) localStorage.setItem("hunch.onboarded", "1");
else localStorage.removeItem("hunch.onboarded");
const BACKSLASH = String.fromCharCode(92);
const win = (p: string) => p.split("/").join(BACKSLASH);
const home = "C:/Users/Sam";
const semantic: Record<string, object> = {
  ready: { state: "ready", message: null },
  setup: { state: "unavailable", code: "setup", message: "AI search is not turned on yet." },
  stopped: { state: "unavailable", code: "download", message: "The connection dropped." },
  loading: { state: "loading", stage: "Loading the AI model", progress: null, message: null },
  download: { state: "loading", stage: "Downloading the AI model", progress: 0.42, downloaded: 416e6, message: null },
};
for (const value of Object.values(semantic)) (value as { download_size?: number }).download_size = 991_156_000;
const folders = ["Documents", "Desktop", "Downloads", "OneDrive", "Pictures", "Music", "Videos"];
const settings = {
  roots: [...folders.map((d) => win(`${home}/${d}`)), "D:" + BACKSLASH + "Archive"],
  excludes: ["node_modules", ".git", "AppData", "dist", "build", "site-packages", win("D:/Archive/Games")],
  watch: true,
  ocr: true,
};

let nextId = 100;
const hit = (name: string, folder: string, file_type: string, location: string, snippet: string, extra: object = {}) => ({
  chunk_id: nextId++ as number | null, path: win(`${home}/${folder}/${name}`), name, file_type, location, snippet,
  line_start: null as number | null, line_end: null as number | null, page_number: null as number | null, slide_number: null as number | null, ...extra,
});

const results: Record<string, ReturnType<typeof hit>[]> = {
  "how do I fix a leaking sink": [
    hit("Home repairs.docx", "Documents/House", "docx", "Page 2", "Kitchen tap drips when closed. Turn off the isolation valve under the counter, take the handle off and replace the worn washer (13 mm, in the drawer by the boiler).", { page_number: 2 }),
    hit("plumber quote - March.pdf", "Downloads", "pdf", "Page 1", "Call-out fee £65 includes inspection of the kitchen mixer tap and replacement of the cartridge if required.", { page_number: 1 }),
    hit("Flat inventory 2025.pdf", "Documents/House", "pdf", "Page 6", "Kitchen: stainless ⟦sink⟧ with single-lever mixer, minor limescale, no visible leaks at check-in.", { page_number: 6 }),
    hit("IMG_4471.jpg", "Pictures/2026/04", "jpg", "Image", "IMG_4471.jpg (image)"),
    hit("call with landlord.mp3", "Music/Voice notes", "mp3", "Audio", "call with landlord.mp3 (audio)"),
  ],
  "INV-2291": [
    hit("Invoices 2026 export.txt", "Documents/Freelance", "txt", "Line 41", "⟦INV-2291⟧  2026-03-14  Brightline Studio  Logo refresh, 3 rounds  £1,200.00  unpaid", { line_start: 41, line_end: 41 }),
    hit("Re overdue payment.txt", "Documents/Freelance/mail", "txt", "Lines 1–12", "Hi Dana, just following up on ⟦INV-2291⟧ from March. It was due on the 13th of April.", { line_start: 1, line_end: 12 }),
    hit("INV-2291.pdf", "Documents/Freelance/Invoices", "pdf", "Filename", "Matched by filename or path", { chunk_id: null }),
  ],
};

const previews: Record<string, string> = {
  "Home repairs.docx": "Kitchen\n\nTap drips when closed. Turn off the isolation valve under the counter, take the handle off and replace the worn washer (13 mm, in the drawer by the boiler). If it still drips, the cartridge needs replacing: take a photo of it to the shop.\n\nBathroom\n\nExtractor fan rattles. Clean the grille and check the screws.\n\nHall\n\nRadiator at the far end stays cold at the top. Bleed it with the key on the hook.",
  "Invoices 2026 export.txt": "INV-2288  2026-02-02  Northwind Café     Menu design          £480.00    paid\nINV-2289  2026-02-19  Halden & Co        Brochure, 12pp       £1,650.00  paid\nINV-2290  2026-03-03  Brightline Studio  Icon set             £720.00    paid\nINV-2291  2026-03-14  Brightline Studio  Logo refresh, 3 rds  £1,200.00  unpaid\nINV-2292  2026-04-01  Pell Physio        Website copy edit    £300.00    paid",
};

const docs = ([
  ["Home repairs.docx", "Documents/House", "docx", 48211], ["Thesis draft v7.docx", "Documents/Uni", "docx", 912004],
  ["Q3 budget review.pptx", "Documents/Work", "pptx", 3301220], ["plumber quote - March.pdf", "Downloads", "pdf", 120554],
  ["Flat inventory 2025.pdf", "Documents/House", "pdf", 2210331], ["IMG_4471.jpg", "Pictures/2026/04", "jpg", 3920110],
  ["notes.md", "Desktop", "md", 6120], ["Invoices 2026 export.txt", "Documents/Freelance", "txt", 18233],
] as [string, string, string, number][]).map(([name, folder, type, size]) => ({
  path: win(`${home}/${folder}/${name}`), name, file_type: type, size, modified_at: "2026-11-30T10:12:00", indexed_at: "2026-12-08T09:41:00", hash: "",
}));

const now = Date.now();
const activity = ([
  ["WINWORD.EXE", "Thesis draft v7.docx - Word", 2], ["chrome.exe", "Trains to Leeds - Google Chrome", 9],
  ["Code.exe", "budget.py - finance - Visual Studio Code", 14], ["explorer.exe", "Downloads", 21], ["Spotify.exe", "Spotify Premium", 33],
] as [string, string, number][]).map(([application, window_title, mins]) => ({
  application, window_title, path: "", event_type: "focus", started_at: new Date(now - mins * 60000).toISOString(), ended_at: "",
}));

mockWindows(view === "spotlight" ? "spotlight" : "main");
mockIPC((cmd, args) => {
  const a = (args ?? {}) as Record<string, string>;
  switch (cmd) {
    case "search_files": return results[a.query] ?? [];
    case "preview_file": {
      const h = Object.values(results).flat().find((x) => x.path === a.path)!;
      return { ...h, size: 48211, query: a.query, content: previews[h.name] ?? h.snippet.replace(/⟦|⟧/g, "") };
    }
    case "semantic_status": return semantic[ai];
    case "list_documents": return fresh ? [] : docs;
    case "document_count": return fresh ? 0 : 5812;
    case "app_info": return { version: "0.1.4", shortcut: ["Ctrl", "Win", "Space"], autostart: true, ai_installed: ai !== "setup" };
    case "set_autostart": return (args as { enabled: boolean }).enabled;
    case "get_index_roots": return settings.roots;
    case "get_settings": return settings;
    case "save_settings": return (args as { settings: object }).settings;
    case "index_state": return { running: !fresh && onboard === null && params.get("progress") !== "0", paused: false, watching: !fresh };
    case "set_paused": return { running: true, paused: (args as { paused: boolean }).paused, watching: true };
    case "get_system_info": return { cpu_percent: 23.4, used_memory: 9.1 * 2 ** 30, total_memory: 16 * 2 ** 30, used_disk: 301 * 2 ** 30, total_disk: 476 * 2 ** 30 };
    case "get_processes_info": return [];
    case "get_recent_activity": return activity;
    default: return null;
  }
}, { shouldMockEvents: true });

async function start() {
  const { default: Root } = view === "spotlight" ? await import("../../src/SpotlightWindow") : await import("../../src/App");
  ReactDOM.createRoot(document.getElementById("root")!).render(<React.StrictMode><Root /></React.StrictMode>);

  // Type the query the way a person would, so React sees it.
  setTimeout(() => {
    const input = document.querySelector<HTMLInputElement>('input[type="search"]');
    if (input && query) {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, query);
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    if (showSettings) void emit("open-settings", null);
    // Walk the first-run setup forward to the requested step.
    const clickText = (labels: string) =>
      [...document.querySelectorAll("button")]
        .find((b) => labels.split("|").some((label) => b.textContent?.trim().startsWith(label)))
        ?.click();
    const steps = ["Get started", "Start indexing|Update and continue", "Continue"];
    steps.slice(0, Number(onboard ?? 0)).forEach((label, i) => setTimeout(() => clickText(label), 150 * (i + 1)));
    if (view === "dashboard" && !fresh && onboard === null && params.get("progress") !== "0") {
      void emit("index-progress", {
        phase: "indexing", total: 5812, scanned: 3904, indexed: 212, skipped: 3678,
        current_path: win(`${home}/Documents/Uni/Lectures/Week 9 - Retrieval.pdf`),
      });
    }
  }, 400);
}
void start();
