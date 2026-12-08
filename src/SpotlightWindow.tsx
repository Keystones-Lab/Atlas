import { useEffect, useRef, useState } from "react";
import SemanticChip from "./SemanticChip";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

import { useFileSearch, type SearchHit } from "./useFileSearch";

interface FilePreview {
  path: string;
  name: string;
  file_type: string;
  size: number;
  line_start: number | null;
  line_end: number | null;
  page_number: number | null;
  slide_number: number | null;
  location: string;
  content: string;
  query: string;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function escapeRegExp(s: string) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function highlightSnippet(snippet: string) {
  const parts = snippet.split(/(⟦|⟧)/);
  let marked = false;
  return parts.map((part, i) => {
    if (part === "⟦") {
      marked = true;
      return null;
    }
    if (part === "⟧") {
      marked = false;
      return null;
    }
    if (marked) {
      return (
        <mark key={i} className="hit-mark">
          {part}
        </mark>
      );
    }
    return <span key={i}>{part}</span>;
  });
}

function highlightPreview(content: string, query: string) {
  if (!query.trim()) return content;
  const tokens = query
    .split(/[^a-zA-Z0-9_]+/)
    .filter((t) => t.length >= 2);
  if (tokens.length === 0) return content;
  const re = new RegExp(`(${tokens.map(escapeRegExp).join("|")})`, "gi");
  const parts = content.split(re);
  return parts.map((part, i) =>
    tokens.some((t) => part.toLowerCase() === t.toLowerCase()) ? (
      <mark key={i} className="hit-mark">
        {part}
      </mark>
    ) : (
      <span key={i}>{part}</span>
    ),
  );
}

/** Standalone Wispr-style overlay window — does not raise the main Hunch window. */
export default function SpotlightWindow() {
  const [query, setQuery] = useState("");
  const [revision, setRevision] = useState(0);
  const { hits, searching, stale, error } = useFileSearch(query, revision);
  const [active, setActive] = useState(0);
  const [loaded, setLoaded] = useState<{ hit: SearchHit; data?: FilePreview; error?: string } | null>(null);
  const activeHit = hits[active];
  const preview = activeHit && loaded?.hit === activeHit ? loaded.data : null;
  const inputRef = useRef<HTMLInputElement>(null);
  async function hide() {
    try {
      await invoke("hide_spotlight");
    } catch (error) {
      console.error(error);
    }
  }

  async function openHit(hit: SearchHit) {
    try {
      await invoke("open_path", {
        path: hit.path,
        pageNumber: hit.page_number,
      });
      await hide();
    } catch (error) {
      console.error(error);
    }
  }

  useEffect(() => {
    document.documentElement.classList.add("spotlight-root");
    document.body.classList.add("spotlight-root");
    window.setTimeout(() => inputRef.current?.focus(), 40);

    const unlisten = listen("spotlight-shown", () => {
      setActive(0);
      setRevision(r => r + 1);
      window.setTimeout(() => inputRef.current?.focus(), 40);
    });

    return () => {
      document.documentElement.classList.remove("spotlight-root");
      document.body.classList.remove("spotlight-root");
      unlisten.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!activeHit) return;
    let current = true;
    const timer = window.setTimeout(() => {
      void invoke<FilePreview>("preview_file", {
        path: activeHit.path, chunkId: activeHit.chunk_id,
        lineStart: activeHit.line_start, lineEnd: activeHit.line_end,
        pageNumber: activeHit.page_number, slideNumber: activeHit.slide_number, query,
      }).then(data => {
        if (current) setLoaded({ hit: activeHit, data });
      }).catch(error => {
        if (current) setLoaded({ hit: activeHit, error: String(error) });
      });
    }, 80);
    return () => { current = false; window.clearTimeout(timer); };
  }, [activeHit, query]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        void hide();
        return;
      }
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActive((i) => (hits.length ? Math.min(i + 1, hits.length - 1) : 0));
        return;
      }
      if (event.key === "ArrowUp") {
        event.preventDefault();
        setActive((i) => Math.max(i - 1, 0));
        return;
      }
      if (event.key === "Enter" && hits[active]) {
        event.preventDefault();
        void openHit(hits[active]);
      }
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [hits, active]);

  const isDocumentPreview =
    preview &&
    /^(pdf|docx?|pptx?|txt|md|markdown)$/i.test(preview.file_type);

  return (
    <div className="spotlight-overlay-shell">
      <div
        className="spotlight-backdrop is-window"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) void hide();
        }}
      >
        <div className="spotlight spotlight-mac" role="dialog" aria-modal="true">
          <div className="spotlight-input-wrap">
            <svg className="spotlight-search-icon" viewBox="0 0 24 24" aria-hidden>
              <circle
                cx="11"
                cy="11"
                r="7"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
              />
              <path
                d="M20 20l-3.5-3.5"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
              />
            </svg>
            <input
              ref={inputRef}
              type="search"
              value={query}
              onChange={(e) => { setActive(0); setQuery(e.target.value); }}
              placeholder="Search inside your files…"
              autoComplete="off"
              autoFocus
            />
            <span className="spotlight-status">
              <SemanticChip />
              {searching ? <span className="spinner" aria-label="Searching" /> : <span className="spotlight-hint">Esc</span>}
            </span>
          </div>

          <div className="spotlight-body">
            <ul className={stale ? "spotlight-results is-stale" : "spotlight-results"} aria-busy={searching}>
              {query.trim() === "" ? (
                <li className="spotlight-empty">
                  Type a phrase you remember — content search, not just filenames.
                </li>
              ) : hits.length === 0 && searching ? (
                Array.from({ length: 4 }, (_, i) => (
                  <li key={`skeleton-${i}`} className="skeleton-row" aria-hidden>
                    <span /><span /><span />
                  </li>
                ))
              ) : hits.length === 0 ? (
                <li className="spotlight-empty">
                  {error || "No matches. Run Update index in Hunch first."}
                </li>
              ) : (
                hits.map((hit, index) => (
                  <li key={`${hit.path}-${hit.location}-${index}`}>
                    <button
                      type="button"
                      className={
                        index === active ? "spotlight-row is-active" : "spotlight-row"
                      }
                      onMouseEnter={() => setActive(index)}
                      onClick={() => void openHit(hit)}
                    >
                      <span className="spotlight-row-name">{hit.name}</span>
                      <span className="spotlight-row-meta">{hit.location}</span>
                      <span className="spotlight-row-snippet">
                        {highlightSnippet(hit.snippet)}
                      </span>
                      <span className="spotlight-row-path" title={hit.path}>
                        {hit.path}
                      </span>
                    </button>
                  </li>
                ))
              )}
            </ul>

            <aside className="spotlight-preview">
              {activeHit && preview ? (
                <div
                  className={
                    isDocumentPreview ? "file-sheet is-document" : "file-sheet"
                  }
                >
                  <div className="file-sheet-bar">
                    <span className="file-sheet-dot" />
                    <span className="file-sheet-dot" />
                    <span className="file-sheet-dot" />
                    <strong>{preview.name}</strong>
                  </div>
                  <div className="file-sheet-meta">
                    <span>{preview.location}</span>
                    <span>{preview.file_type || "file"}</span>
                    {preview.size > 0 ? (
                      <span>{formatBytes(preview.size)}</span>
                    ) : null}
                  </div>
                  <p className="file-sheet-path" title={preview.path}>
                    {preview.path}
                  </p>
                  <pre className="file-sheet-body">
                    {highlightPreview(
                      preview.content || activeHit.snippet.replace(/⟦|⟧/g, ""),
                      preview.query || query,
                    )}
                  </pre>
                  <button
                    type="button"
                    className="btn-primary preview-open"
                    onClick={() => void openHit(activeHit)}
                  >
                    Open
                    {preview.location && preview.location !== "Filename"
                      ? ` · ${preview.location}`
                      : ""}
                  </button>
                </div>
              ) : (
                <div className="preview-empty">
                  <p>{activeHit ? (loaded?.hit === activeHit && loaded.error) || "Loading preview…" : "Select a result to preview"}</p>
                </div>
              )}
            </aside>
          </div>
        </div>
      </div>
    </div>
  );
}
