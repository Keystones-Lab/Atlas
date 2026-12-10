import { invoke } from "@tauri-apps/api/core";
import type { AiSetup } from "./useAppInfo";
import { formatSize, isDownloading, needsSetup, type SemanticStatus } from "./useSemanticStatus";

interface Props {
  status: SemanticStatus & { refresh: () => void };
  setup: AiSetup;
}

function Bar({ value }: { value?: number | null }) {
  const known = value != null;
  return (
    <div
      className={known ? "progress" : "progress is-indeterminate"}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={known ? Math.round(value * 100) : undefined}
    >
      <span style={known ? { width: `${Math.max(2, value * 100)}%` } : undefined} />
    </div>
  );
}

/** Everything about AI search in one place: turn it on, follow its progress, fix it. */
export default function AiSearchCard({ status, setup }: Props) {
  const size = formatSize(status.download_size ?? 990e6);
  const retry = async () => {
    await invoke("start_semantic");
    status.refresh();
  };

  if (status.state === "ready") {
    return (
      <div className="ai-card is-ready">
        <h3><span className="ai-check" aria-hidden>✓</span> AI search is on</h3>
        <p className="ai-note">Hunch understands what your files, photos and recordings are about. It runs on this PC, offline.</p>
      </div>
    );
  }

  if (isDownloading(status)) {
    return (
      <div className="ai-card is-busy">
        <h3>Downloading the AI model · {Math.round((status.progress ?? 0) * 100)}%</h3>
        <Bar value={status.progress} />
        <p className="ai-note">
          {formatSize(status.downloaded ?? 0)} of {size}, only this once. You can keep using Hunch: keyword
          search already works, and a stopped download picks up where it left off.
        </p>
        <div className="ai-actions">
          <button type="button" className="btn-ghost" onClick={() => void setup.cancel()}>Pause download</button>
        </div>
      </div>
    );
  }

  if (status.state === "loading") {
    return (
      <div className="ai-card is-busy">
        <h3>{status.stage ?? "Starting AI search"}…</h3>
        <Bar />
        <p className="ai-note">A few seconds. Keyword search works in the meantime.</p>
      </div>
    );
  }

  if (needsSetup(status)) {
    return (
      <div className="ai-card">
        <h3>Turn on AI search</h3>
        <p className="ai-note">
          Find files by what they mean, not only the words in them, including photos, screenshots and voice
          notes. Hunch downloads Google's EmbeddingGemma 2 model once ({size}). After that it runs offline, on
          this PC, and nothing you index leaves it.
        </p>
        <div className="ai-actions">
          <button type="button" className="btn-primary" onClick={() => void setup.start()}>Turn on AI search</button>
        </div>
      </div>
    );
  }

  if (status.state === "unavailable" && status.code === "download") {
    return (
      <div className="ai-card is-error">
        <h3>The download stopped</h3>
        <p className="ai-note">{status.message ?? "The connection dropped."} What arrived is kept, so trying again resumes it.</p>
        <div className="ai-actions">
          <button type="button" className="btn-primary" onClick={() => void setup.start()}>Resume download</button>
        </div>
      </div>
    );
  }

  if (status.state === "unavailable") {
    return (
      <div className="ai-card is-error">
        <h3>AI search could not start</h3>
        <p className="ai-note">{status.message ?? "The model stopped unexpectedly."} Keyword search still works.</p>
        <div className="ai-actions">
          <button type="button" className="btn-primary" onClick={() => void retry()}>Try again</button>
          <button type="button" className="btn-ghost" onClick={() => void setup.start()}>Check the download</button>
        </div>
      </div>
    );
  }

  return (
    <div className="ai-card is-busy">
      <h3>Starting AI search…</h3>
      <Bar />
    </div>
  );
}
