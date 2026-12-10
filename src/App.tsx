import { useEffect, useRef, useState } from "react";
import { SemanticPill } from "./SemanticChip";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";
import "./Onboarding.css";
import { useFileSearch } from "./useFileSearch";
import { isDownloading, useSemanticStatus } from "./useSemanticStatus";
import { onboarding, useAiSetup, useAppInfo } from "./useAppInfo";
import Onboarding, { Keys } from "./Onboarding";
import AiSearchCard from "./AiSearchCard";
import SettingsPanel from "./Settings";
import { useSettings } from "./useSettings";

const EXAMPLES = [
  "meeting notes about the budget",
  "how to set up the printer",
  "photo of a receipt",
  "voice note about the deposit",
];

function greeting(date: Date) {
  const hour = date.getHours();
  if (hour < 5) return "Working late";
  if (hour < 12) return "Good morning";
  if (hour < 18) return "Good afternoon";
  return "Good evening";
}

interface SystemInfo {
  cpu_percent: number;
  used_memory: number;
  total_memory: number;
  used_disk: number;
  total_disk: number;
}

interface ProcessInfo {
  process_name: string;
  cpu_usage: number;
  memory_used: number;
  process_id: number;
}

interface ActivityEvent {
  started_at: string;
  ended_at: string;
  application: string;
  window_title: string;
  path: string;
  event_type: string;
}

interface DocumentRow {
  path: string;
  name: string;
  file_type: string;
  size: number;
  modified_at: string;
  indexed_at: string;
  hash: string;
}

interface IndexDoneEvent {
  ok: boolean;
  indexed: number;
  skipped: number;
  scanned: number;
  roots: string[];
  error: string | null;
}

function progressMessage(p: IndexProgress) {
  if (p.phase === "scanning") return "Looking through your folders…";
  if (p.phase === "loading_model") return "Starting the AI model…";
  if (p.phase === "paused") return "Paused. Resume to keep reading your files.";
  if (p.phase === "cleaning") return "Forgetting files that were moved or deleted…";
  const done = p.total ? ` · ${p.scanned.toLocaleString()} of ${p.total.toLocaleString()}` : "";
  return `Reading files${done} · ${p.indexed.toLocaleString()} new · ${p.skipped.toLocaleString()} unchanged`;
}

interface IndexProgress {
  phase: "scanning" | "loading_model" | "indexing" | "paused" | "cleaning";
  total: number;
  indexed: number;
  skipped: number;
  scanned: number;
  current_path: string;
}

type MainTab = "processes" | "library" | "search";

function formatGiB(bytes: number): string {
  const gib = bytes / (1024 * 1024 * 1024);
  if (gib >= 10) return gib.toFixed(1) + " GB";
  return gib.toFixed(2) + " GB";
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatTime(iso: string): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false,
  });
}

function percent(used: number, total: number): number {
  if (!total) return 0;
  return Math.min(100, (used / total) * 100);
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

function loadTone(value: number): "ok" | "warn" | "crit" {
  if (value >= 85) return "crit";
  if (value >= 60) return "warn";
  return "ok";
}

function Meter({
  label,
  valueLabel,
  value,
}: {
  label: string;
  valueLabel: string;
  value: number;
}) {
  const clamped = Math.min(Math.max(value, 0), 100);
  return (
    <div className="meter">
      <div className="meter-top">
        <span className="meter-label">{label}</span>
        <span className={`meter-value tone-${loadTone(clamped)}`}>{valueLabel}</span>
      </div>
      <div className="meter-track" aria-hidden>
        <div
          className={`meter-fill tone-${loadTone(clamped)}`}
          style={{ width: `${clamped}%` }}
        />
      </div>
    </div>
  );
}

function App() {
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [processInfo, setProcessInfo] = useState<ProcessInfo[]>([]);
  const [activity, setActivity] = useState<ActivityEvent | null>(null);
  const [history, setHistory] = useState<ActivityEvent[]>([]);
  const [documents, setDocuments] = useState<DocumentRow[]>([]);
  const [revision, setRevision] = useState(0);
  const [query, setQuery] = useState("");
  const { hits, searching, stale, error: searchError } = useFileSearch(query, revision);
  const [progress, setProgress] = useState<IndexProgress | null>(null);
  const [clock, setClock] = useState(() => new Date());
  const [selectedPid, setSelectedPid] = useState<number | null>(null);
  const [mainTab, setMainTab] = useState<MainTab>("search");
  const [indexing, setIndexing] = useState(false);
  const [indexMessage, setIndexMessage] = useState<string | null>(null);
  const [documentTotal, setDocumentTotal] = useState(0);
  const semantic = useSemanticStatus();
  const setup = useAiSetup(semantic.refresh);
  const { info, setAutostart } = useAppInfo();
  const settingsApi = useSettings();
  const indexRoots = settingsApi.settings?.roots ?? [];
  const [showSettings, setShowSettings] = useState(false);
  const [onboardingStep, setOnboardingStep] = useState<number | null>(() => (onboarding.done() ? null : 0));
  const shortcut = info?.shortcut ?? null;
  const indexFraction =
    progress && progress.phase === "indexing" && progress.total ? progress.scanned / progress.total : null;

  function closeOnboarding() {
    onboarding.finish();
    setOnboardingStep(null);
  }

  const documentRequest = useRef(0);
  const documentLimit = useRef(400);
  const [hasMore, setHasMore] = useState(false);
  async function loadDocuments() {
    const request = ++documentRequest.current;
    try {
      const limit = documentLimit.current;
      const rows = await invoke<DocumentRow[]>("list_documents", { limit: limit + 1 });
      if (request === documentRequest.current) {
        setHasMore(rows.length > limit);
        setDocuments(rows.slice(0, limit));
      }
      setDocumentTotal(await invoke<number>("document_count"));
    } catch (error) {
      if (request === documentRequest.current) setIndexMessage(String(error));
    }
  }

  async function handleIndex() {
    setIndexing(true);
    setIndexMessage(
      documents.length > 0
        ? "Checking for new or changed files…"
        : "Indexing in background… app stays usable",
    );
    try {
      await invoke("index_files");
    } catch (error) {
      console.error("Index failed", error);
      setIndexing(false);
      setIndexMessage(error instanceof Error ? error.message : String(error));
    }
  }

  async function handleOpen(path: string, pageNumber?: number | null) {
    try {
      await invoke("open_path", {
        path,
        pageNumber: pageNumber ?? null,
      });
    } catch (error) {
      console.error("Open failed", error);
    }
  }

  function openSpotlightOverlay() {
    void invoke("open_spotlight_window");
  }

  useEffect(() => {
    let cancelled = false;

    let sampling = false;
    async function refreshMetrics() {
      if (sampling || document.hidden) return;
      sampling = true;
      try {
        const [sys, procs] = await Promise.all([
          invoke<SystemInfo>("get_system_info"),
          invoke<ProcessInfo[]>("get_processes_info"),
        ]);
        if (!cancelled) {
          setSystemInfo(sys);
          setProcessInfo(procs);
        }
      } catch (error) {
        console.error("Failed to refresh metrics", error);
      } finally {
        sampling = false;
      }
    }

    async function loadHistory() {
      try {
        const rows = await invoke<ActivityEvent[]>("get_recent_activity");
        if (!cancelled) {
          setHistory(prev => {
            const known = new Set(prev.map(item => item.started_at));
            return [...prev, ...rows.filter(item => !known.has(item.started_at))].slice(0, 20);
          });
          setActivity((prev) => prev ?? rows[0] ?? null);
        }
      } catch (error) {
        console.error("Failed to load activity", error);
      }
    }

    refreshMetrics();

    const metricsTimer = window.setInterval(refreshMetrics, 2000);
    const clockTimer = window.setInterval(() => setClock(new Date()), 1000);

    const unlistenPromise = listen<ActivityEvent>("activity-changed", (event) => {
      if (cancelled) return;
      setActivity(event.payload);
      setHistory((prev) => [event.payload, ...prev].slice(0, 20));
    });

    let lastLibraryRead = 0;
    const unlistenProgress = listen<IndexProgress>("index-progress", (event) => {
      if (cancelled) return;
      if (Date.now() - lastLibraryRead > 3000) {
        lastLibraryRead = Date.now();
        void loadDocuments();
      }
      setIndexing(true);
      setProgress(event.payload);
      setIndexMessage(progressMessage(event.payload));
    });

    const unlistenDone = listen<IndexDoneEvent>("index-done", async (event) => {
      if (cancelled) return;
      setIndexing(false);
      setProgress(null);
      if (event.payload.ok) {
        const { indexed, skipped, scanned } = event.payload;
        if (event.payload.error) {
          setIndexMessage(`${indexed} indexed. ${event.payload.error}`);
        } else if (indexed === 0 && skipped > 0) {
          setIndexMessage(
            `Up to date — ${skipped} unchanged file${skipped === 1 ? "" : "s"} (scanned ${scanned})`,
          );
        } else {
          setIndexMessage(
            `${indexed} new/changed · ${skipped} unchanged · ${scanned} scanned`,
          );
        }
      } else {
        setIndexMessage(event.payload.error ?? "Index failed");
      }
      setRevision(r => r + 1);
      await loadDocuments();
    });

    // The folder watcher indexed or removed files: show them.
    const unlistenUpdated = listen("index-updated", () => {
      if (!cancelled) void loadDocuments();
    });
    // The tray menu's Settings item.
    const unlistenSettings = listen("open-settings", () => {
      if (!cancelled) setShowSettings(true);
    });

    // Subscribe first so completion between mount and the initial read cannot be missed.
    void unlistenDone.then(() => { if (!cancelled) void loadDocuments(); });
    void unlistenPromise.then(() => { if (!cancelled) void loadHistory(); });
    return () => {
      ++documentRequest.current;
      cancelled = true;
      window.clearInterval(metricsTimer);
      window.clearInterval(clockTimer);
      unlistenPromise.then((unlisten) => unlisten());
      unlistenProgress.then((unlisten) => unlisten());
      unlistenDone.then((unlisten) => unlisten());
      unlistenUpdated.then((unlisten) => unlisten());
      unlistenSettings.then((unlisten) => unlisten());
    };
  }, []);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      const isMod = event.ctrlKey || event.metaKey;
      const kCombo = isMod && event.key.toLowerCase() === "k";
      const shiftSpace =
        isMod && event.shiftKey && event.code === "Space";
      if (kCombo || shiftSpace) {
        event.preventDefault();
        openSpotlightOverlay();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const cpu = systemInfo?.cpu_percent ?? 0;
  const ramPct = systemInfo
    ? percent(systemInfo.used_memory, systemInfo.total_memory)
    : 0;
  const diskPct = systemInfo
    ? percent(systemInfo.used_disk, systemInfo.total_disk)
    : 0;

  return (
    <div className="app">
      <header className="chrome">
        <div className="chrome-brand">
          <img
            className="brand-mark"
            src="/hunch.svg"
            alt=""
            width={28}
            height={28}
          />
          <div>
            <h1>Hunch</h1>
            <p className="chrome-tag">Search inside your files</p>
          </div>
        </div>
        <div className="chrome-meta">
          {/* <button
            type="button"
            className="btn-ghost"
            onClick={openSpotlightOverlay}
          >
            Spotlight
            <kbd>Ctrl</kbd>
            <kbd>Win</kbd>
            <kbd>Space</kbd>
          </button> */}
          <button className="btn-ghost" onClick={() => setOnboardingStep(0)}>Getting started</button>
          <button className="btn-ghost" onClick={() => setShowSettings(true)}>Settings</button>
          <SemanticPill status={semantic} onClick={() => setShowSettings(true)} />
          <span className="status">
            <span className="status-dot" />
            Live
          </span>
          <time dateTime={clock.toISOString()}>
            {clock.toLocaleTimeString([], { hour12: false })}
          </time>
        </div>
      </header>

      <div className="workspace">
        <aside className="rail">
          <section className="focus">
            <div className="section-label">Active window</div>
            {activity ? (
              <div key={activity.started_at} className="focus-body">
                <p className="focus-app">{activity.application}</p>
                <p className="focus-title">
                  {activity.window_title || "Untitled window"}
                </p>
                <dl className="focus-facts">
                  <div>
                    <dt>Started</dt>
                    <dd>{formatTime(activity.started_at)}</dd>
                  </div>
                  <div>
                    <dt>Path</dt>
                    <dd title={activity.path}>{activity.path || "—"}</dd>
                  </div>
                </dl>
              </div>
            ) : (
              <div className="focus-body idle">
                <p className="focus-app">Waiting for focus</p>
                <p className="focus-title">
                  Switch to another app and Hunch shows it here.
                </p>
              </div>
            )}
          </section>

          <section className="performance">
            <div className="section-label">Machine</div>
            <Meter label="CPU" valueLabel={`${cpu.toFixed(1)}%`} value={cpu} />
            <Meter
              label="Memory"
              valueLabel={
                systemInfo
                  ? `${formatGiB(systemInfo.used_memory)} / ${formatGiB(systemInfo.total_memory)}`
                  : "—"
              }
              value={ramPct}
            />
            <Meter
              label="Disk C:"
              valueLabel={
                systemInfo
                  ? `${formatGiB(systemInfo.used_disk)} / ${formatGiB(systemInfo.total_disk)}`
                  : "—"
              }
              value={diskPct}
            />
          </section>

          <section className="index-panel">
            <div className="section-label">Remember</div>
            <p className="index-copy">
              {settingsApi.state.paused
                ? "Indexing is paused. Search still works with what Hunch already read."
                : settingsApi.state.watching
                  ? "Watching your folders. New and changed files are searchable within seconds."
                  : "Hunch reads your files once to build a private index on this PC. Updates only read new and changed files."}
            </p>
            <button
              type="button"
              className="btn-primary"
              onClick={handleIndex}
              disabled={indexing}
            >
              {indexing
                ? "Updating in background…"
                : documents.length > 0
                  ? "Update index"
                  : "Index this PC"}
            </button>
            {indexing && progress ? (
              <div
                className={progress.total && progress.phase === "indexing" ? "progress" : "progress is-indeterminate"}
                role="progressbar"
                aria-valuemin={0}
                aria-valuemax={progress.total || undefined}
                aria-valuenow={progress.total ? progress.scanned : undefined}
              >
                <span style={progress.total ? { width: `${Math.round((100 * progress.scanned) / progress.total)}%` } : undefined} />
              </div>
            ) : null}
            {indexMessage ? <p className="index-status">{indexMessage}</p> : null}
            {indexing && progress?.current_path && progress.phase === "indexing" ? (
              <p className="index-path" title={progress.current_path}>{progress.current_path}</p>
            ) : null}
            <div className="index-controls">
              {indexing || settingsApi.state.paused ? (
                <button type="button" className="btn-ghost" onClick={() => void settingsApi.setPaused(!settingsApi.state.paused)}>
                  {settingsApi.state.paused ? "Resume" : "Pause"}
                </button>
              ) : null}
              <button type="button" className="btn-ghost" onClick={() => setShowSettings(true)}>Choose folders</button>
            </div>
            <p className="index-meta">
              {settingsApi.state.watching ? <span className="watch-dot" aria-hidden /> : null}
              {documentTotal.toLocaleString()} files remembered
            </p>
            {indexRoots.length > 0 ? (
              <ul className="root-list">
                {indexRoots.map((root) => (
                  <li key={root} title={root}>
                    {root}
                  </li>
                ))}
              </ul>
            ) : null}
          </section>

          <section className="timeline">
            <div className="section-label">Focus history</div>
            <ol className="timeline-list">
              {history.length === 0 ? (
                <li className="timeline-empty">No switches yet…</li>
              ) : (
                history.map((item, index) => {
                  const isCurrent =
                    index === 0 && activity?.started_at === item.started_at;
                  return (
                    <li
                      key={`${item.started_at}-${item.application}-${index}`}
                      className={isCurrent ? "is-current" : undefined}
                    >
                      <time dateTime={item.started_at} title={new Date(item.started_at).toLocaleString()}>{formatTime(item.started_at)}</time>
                      <div>
                        <strong>{item.application}</strong>
                        <span title={item.window_title}>{item.window_title || "Untitled"}</span>
                      </div>
                    </li>
                  );
                })
              )}
            </ol>
          </section>
        </aside>

        <main className="main">
          <div className="table-toolbar">
            <div>
              <div className="tab-row" role="tablist">
                <button
                  type="button"
                  role="tab"
                  aria-selected={mainTab === "search"}
                  className={mainTab === "search" ? "tab is-active" : "tab"}
                  onClick={() => setMainTab("search")}
                >
                  Find
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={mainTab === "processes"}
                  className={mainTab === "processes" ? "tab is-active" : "tab"}
                  onClick={() => setMainTab("processes")}
                >
                  Processes
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={mainTab === "library"}
                  className={mainTab === "library" ? "tab is-active" : "tab"}
                  onClick={() => setMainTab("library")}
                >
                  Library
                </button>
              </div>
              <p>
                {mainTab === "search"
                  ? shortcut
                    ? `Search from any app with ${shortcut.join("+")}, even when Hunch is closed to the tray`
                    : "Search your files by meaning or by exact words"
                  : mainTab === "processes"
                    ? "Top CPU consumers · live sample"
                    : "Indexed file catalog · click to open"}
              </p>
            </div>
            <span className="count">
              {mainTab === "search"
                ? searching
                  ? "Searching…"
                  : `${hits.length} hits`
                : mainTab === "processes"
                  ? `${processInfo.length} shown`
                  : `${documents.length} shown`}
            </span>
          </div>

          {mainTab === "search" ? (
            <div className="search-bar">
              <input
                type="search"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search across indexed files on this PC…"
              />
            </div>
          ) : null}

          <div className="table-wrap">
            {mainTab === "search" ? (
              <ul className={stale ? "hit-list is-stale" : "hit-list"} aria-busy={searching}>
                {query.trim() === "" ? (
                  <li className="hit-empty">
                    <div className="home">
                      <h2 className="home-title">{greeting(clock)}.</h2>
                      <p className="home-sub">
                        {documentTotal > 0
                          ? "What are you looking for? Describe it in your own words."
                          : "Index your files once, then describe what you are looking for."}
                      </p>
                      <div className="home-stats">
                        <div>
                          <strong>{documentTotal.toLocaleString()}</strong>
                          <span>files remembered</span>
                        </div>
                        <div>
                          <strong>{semantic.state === "ready" ? "On" : isDownloading(semantic) ? `${Math.round((semantic.progress ?? 0) * 100)}%` : semantic.state === "loading" ? "Starting" : "Off"}</strong>
                          <span>AI search</span>
                        </div>
                        <div>
                          {shortcut ? <Keys keys={shortcut} /> : <strong>—</strong>}
                          <span>search from any app</span>
                        </div>
                      </div>
                      {documentTotal === 0 && !indexing ? (
                        <div className="home-cta">
                          <button type="button" className="btn-primary btn-large" onClick={handleIndex}>Index this PC</button>
                          <span>
                            Reads {indexRoots.length > 0 ? `${indexRoots.length} folders` : "your Documents, Desktop, Downloads and media folders"}.
                            Your files stay where they are. <button type="button" className="link-button" onClick={() => setShowSettings(true)}>Choose folders</button>
                          </span>
                        </div>
                      ) : null}
                      {semantic.state !== "ready" ? <AiSearchCard status={semantic} setup={setup} /> : null}
                      {documentTotal > 0 ? (
                        <div className="home-examples">
                          <span>Try</span>
                          {EXAMPLES.map(example => (
                            <button key={example} type="button" onClick={() => setQuery(example)}>{example}</button>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  </li>
                ) : hits.length === 0 && searching ? (
                  Array.from({ length: 4 }, (_, i) => (
                  <li key={`skeleton-${i}`} className="skeleton-row" aria-hidden>
                    <span /><span /><span />
                  </li>
                ))
                ) : hits.length === 0 ? (
                  <li className="hit-empty">
                    <div className="empty-state">
                      <h3>{searchError ? "Search unavailable" : "No matches"}</h3>
                      <p>{searchError || "Try another word, or update the index after adding files."}</p>
                    </div>
                  </li>
                ) : (
                  hits.map((hit, index) => (
                    <li key={`${hit.path}-${hit.location}-${index}`}>
                      <button
                        type="button"
                        className="hit"
                        onClick={() => handleOpen(hit.path, hit.page_number)}
                      >
                        <div className="hit-top">
                          <strong>{hit.name}</strong>
                          <span className="hit-lines">{hit.location}</span>
                        </div>
                        <p className="hit-snippet">{highlightSnippet(hit.snippet)}</p>
                        <p className="hit-path" title={hit.path}>
                          {hit.path}
                        </p>
                      </button>
                    </li>
                  ))
                )}
              </ul>
            ) : mainTab === "processes" ? (
              <table>
                <thead>
                  <tr>
                    <th className="col-name">Name</th>
                    <th className="col-pid">PID</th>
                    <th className="col-cpu">CPU</th>
                    <th className="col-mem">Memory</th>
                    <th className="col-bar" aria-label="CPU share" />
                  </tr>
                </thead>
                <tbody>
                  {processInfo.length === 0 ? (
                    <tr>
                      <td colSpan={5} className="table-empty">
                        Collecting process samples…
                      </td>
                    </tr>
                  ) : (
                    processInfo.map((item) => {
                      const share = Math.min(item.cpu_usage, 100);
                      return (
                        <tr
                          key={item.process_id}
                          className={
                            selectedPid === item.process_id
                              ? "is-selected"
                              : undefined
                          }
                          onClick={() => setSelectedPid(item.process_id)}
                        >
                          <td className="col-name">{item.process_name}</td>
                          <td className="col-pid">{item.process_id}</td>
                          <td className={`col-cpu tone-${loadTone(share)}`}>
                            {item.cpu_usage.toFixed(1)}%
                          </td>
                          <td className="col-mem">
                            {formatGiB(item.memory_used)}
                          </td>
                          <td className="col-bar">
                            <div className="spark">
                              <div style={{ width: `${share}%` }} />
                            </div>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            ) : (
              <table>
                <thead>
                  <tr>
                    <th className="col-doc-name">Name</th>
                    <th className="col-doc-type">Type</th>
                    <th className="col-doc-size">Size</th>
                    <th className="col-doc-path">Path</th>
                    <th className="col-doc-time">Indexed</th>
                  </tr>
                </thead>
                <tbody>
                  {documents.length === 0 ? (
                    <tr>
                      <td colSpan={5} className="table-empty">
                        No documents yet. Click Index this PC once.
                      </td>
                    </tr>
                  ) : (
                    documents.map((doc) => (
                      <tr
                        key={doc.path}
                        className="is-clickable"
                        onClick={() => handleOpen(doc.path)}
                      >
                        <td className="col-doc-name" title={doc.name}>
                          {doc.name}
                        </td>
                        <td className="col-doc-type">{doc.file_type || "—"}</td>
                        <td className="col-doc-size">{formatBytes(doc.size)}</td>
                        <td className="col-doc-path" title={doc.path}>
                          {doc.path}
                        </td>
                        <td className="col-doc-time">
                          {formatTime(doc.indexed_at)}
                        </td>
                      </tr>
                    ))
                  )}
                  {hasMore && <tr><td colSpan={5}>
                    <button className="btn-ghost" onClick={() => {
                      documentLimit.current += 400;
                      void loadDocuments();
                    }}>Show more files</button>
                  </td></tr>}
                </tbody>
              </table>
            )}
          </div>
        </main>
      </div>
      {showSettings ? (
        <SettingsPanel
          api={settingsApi}
          status={semantic}
          setup={setup}
          info={info}
          setAutostart={setAutostart}
          onIndex={handleIndex}
          onClose={() => setShowSettings(false)}
        />
      ) : null}
      {onboardingStep !== null ? (
        <Onboarding
          settings={settingsApi}
          initialStep={onboardingStep}
          documents={documentTotal}
          indexing={indexing}
          indexMessage={indexMessage}
          indexFraction={indexFraction}
          onIndex={handleIndex}
          status={semantic}
          setup={setup}
          info={info}
          setAutostart={setAutostart}
          onClose={closeOnboarding}
        />
      ) : null}
    </div>
  );
}

export default App;
