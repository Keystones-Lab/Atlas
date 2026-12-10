import { useEffect, useState } from "react";
import AiSearchCard from "./AiSearchCard";
import type { AiSetup, AppInfo } from "./useAppInfo";
import type { SemanticStatus } from "./useSemanticStatus";
import type { Settings as SettingsValue, SettingsApi } from "./useSettings";

function sameFolder(a: string, b: string) {
  return a.replace(/[\\/]+$/, "").toLowerCase() === b.replace(/[\\/]+$/, "").toLowerCase();
}

/** The folders Hunch reads, with Add and Remove. */
export function FolderEditor({ api }: { api: SettingsApi }) {
  const { settings, save, addFolder } = api;
  if (!settings) return <p className="settings-muted">Reading your settings…</p>;

  async function add() {
    if (!settings) return;
    const folder = await addFolder();
    if (folder && !settings.roots.some(root => sameFolder(root, folder))) {
      await save({ ...settings, roots: [...settings.roots, folder] });
    }
  }

  return (
    <div className="folder-editor">
      {settings.roots.length === 0 ? (
        <p className="settings-muted">No folders yet. Add one so Hunch has something to read.</p>
      ) : (
        <ul className="folder-list">
          {settings.roots.map(root => (
            <li key={root}>
              <span className="folder-path" title={root}>{root}</span>
              <button
                type="button"
                className="folder-remove"
                aria-label={`Stop reading ${root}`}
                title="Stop reading this folder and forget its files"
                onClick={() => void save({ ...settings, roots: settings.roots.filter(r => r !== root) })}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
      <button type="button" className="btn-ghost folder-add" onClick={() => void add()}>
        + Add a folder or drive
      </button>
    </div>
  );
}

function SkipEditor({ settings, save }: { settings: SettingsValue; save: (s: SettingsValue) => Promise<void> }) {
  const [draft, setDraft] = useState("");
  function add() {
    const value = draft.trim();
    if (!value || settings.excludes.some(e => e.toLowerCase() === value.toLowerCase())) return;
    void save({ ...settings, excludes: [...settings.excludes, value] });
    setDraft("");
  }
  return (
    <div className="skip-editor">
      <ul className="skip-list">
        {settings.excludes.map(name => (
          <li key={name}>
            <span>{name}</span>
            <button
              type="button"
              aria-label={`Read ${name} folders again`}
              onClick={() => void save({ ...settings, excludes: settings.excludes.filter(e => e !== name) })}
            >
              ×
            </button>
          </li>
        ))}
      </ul>
      <form className="skip-add" onSubmit={e => { e.preventDefault(); add(); }}>
        <input
          value={draft}
          onChange={e => setDraft(e.target.value)}
          placeholder="A folder name like node_modules, or a path like D:\Games"
          aria-label="Folder to skip"
        />
        <button type="submit" className="btn-ghost" disabled={!draft.trim()}>Skip it</button>
      </form>
    </div>
  );
}

function Toggle({ checked, onChange, title, detail }: { checked: boolean; onChange: (v: boolean) => void; title: string; detail: string }) {
  return (
    <label className="settings-toggle">
      <span>
        <strong>{title}</strong>
        <span>{detail}</span>
      </span>
      <input type="checkbox" role="switch" checked={checked} onChange={e => onChange(e.target.checked)} />
    </label>
  );
}

interface Props {
  api: SettingsApi;
  status: SemanticStatus & { refresh: () => void };
  setup: AiSetup;
  info: AppInfo | null;
  setAutostart: (enabled: boolean) => Promise<void>;
  onIndex: () => void;
  onClose: () => void;
}

export default function SettingsPanel({ api, status, setup, info, setAutostart, onIndex, onClose }: Props) {
  const { settings, save, state, setPaused } = api;

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="onboarding" role="dialog" aria-modal="true" aria-labelledby="settings-title" onMouseDown={e => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="onboarding-card settings-card">
        <div className="settings-head">
          <h2 id="settings-title">Settings</h2>
          <button type="button" className="btn-ghost" onClick={onClose}>Done</button>
        </div>

        <section className="settings-section">
          <h3>Folders Hunch reads</h3>
          <p className="settings-muted">Everything inside these folders is searchable. Removing one also removes its files from the index; the files themselves are never touched.</p>
          <FolderEditor api={api} />
        </section>

        {settings ? (
          <section className="settings-section">
            <h3>Skip these folders</h3>
            <p className="settings-muted">Folders with these names are skipped wherever they are, so build caches and app data do not crowd out your documents.</p>
            <SkipEditor settings={settings} save={save} />
          </section>
        ) : null}

        {settings ? (
          <section className="settings-section">
            <h3>Indexing</h3>
            <Toggle
              checked={settings.watch}
              onChange={watch => void save({ ...settings, watch })}
              title="Keep the index up to date"
              detail={state.watching ? "Watching your folders. New and changed files are searchable within seconds." : "Files are read when you choose Update index."}
            />
            <Toggle
              checked={settings.ocr}
              onChange={ocr => void save({ ...settings, ocr })}
              title="Read text in pictures and scanned PDFs"
              detail="Uses the OCR built into Windows, on this PC. Screenshots, photos of receipts and scans become searchable by their words."
            />
            <div className="settings-row">
              <button type="button" className="btn-ghost" onClick={onIndex} disabled={state.running}>
                {state.running ? "Updating…" : "Update index now"}
              </button>
              <button type="button" className="btn-ghost" onClick={() => void setPaused(!state.paused)}>
                {state.paused ? "Resume indexing" : "Pause indexing"}
              </button>
              {state.paused ? <span className="settings-badge">Paused</span> : null}
            </div>
          </section>
        ) : null}

        <section className="settings-section">
          <h3>AI search</h3>
          <AiSearchCard status={status} setup={setup} />
        </section>

        <section className="settings-section">
          <h3>Windows</h3>
          <Toggle
            checked={info?.autostart ?? false}
            onChange={enabled => void setAutostart(enabled)}
            title="Start Hunch when I sign in"
            detail="It waits in the notification area, so search is ready the moment you need it."
          />
          {info ? <p className="settings-muted settings-version">Hunch {info.version}</p> : null}
        </section>
      </div>
    </div>
  );
}
