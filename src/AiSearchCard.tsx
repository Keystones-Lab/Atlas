import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { SetupEvent } from "./useAppInfo";
import { needsSetup, type SemanticStatus } from "./useSemanticStatus";

const PYTHON_STORE = "https://apps.microsoft.com/detail/9ncvdn91xzqp";

interface Props {
  status: SemanticStatus & { refresh: () => void };
  setup: { event: SetupEvent | null; running: boolean; start: () => void };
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
  const retry = async () => {
    await invoke("start_semantic");
    status.refresh();
  };

  if (setup.running && setup.event) {
    return (
      <div className="ai-card is-busy">
        <h3>{setup.event.message}</h3>
        <Bar />
        <p className="ai-note">
          {setup.event.detail ? `Getting ${setup.event.detail}. ` : ""}
          You can keep using Hunch. Keyword search already works.
        </p>
      </div>
    );
  }

  if (status.state === "ready") {
    return (
      <div className="ai-card is-ready">
        <h3><span className="ai-check" aria-hidden>✓</span> AI search is on</h3>
        <p className="ai-note">Hunch understands what your files mean. It runs on this PC, offline.</p>
      </div>
    );
  }

  if (status.state === "loading") {
    const downloading = status.stage?.startsWith("Downloading");
    return (
      <div className="ai-card is-busy">
        <h3>
          {status.stage ?? "Starting AI search"}
          {status.progress != null ? ` · ${Math.round(status.progress * 100)}%` : "…"}
        </h3>
        <Bar value={status.progress} />
        <p className="ai-note">
          {downloading
            ? "About 1.5 GB, only this once. After that it works offline."
            : "Usually under a minute. Keyword search works in the meantime."}
        </p>
      </div>
    );
  }

  if (setup.event?.step === "error") {
    const [headline, ...rest] = setup.event.message.split("\n");
    return (
      <div className="ai-card is-error">
        <h3>{setup.event.code === "no_python" ? "One more thing: Python" : "Setup did not finish"}</h3>
        <p className="ai-note">{headline}</p>
        {rest.length > 0 ? (
          <details className="ai-details">
            <summary>Details</summary>
            <pre>{rest.join("\n")}</pre>
          </details>
        ) : null}
        <div className="ai-actions">
          {setup.event.code === "no_python" ? (
            <button type="button" className="btn-primary" onClick={() => void openUrl(PYTHON_STORE)}>
              Get Python 3.12
            </button>
          ) : null}
          <button type="button" className={setup.event.code === "no_python" ? "btn-ghost" : "btn-primary"} onClick={setup.start}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  if (needsSetup(status)) {
    return (
      <div className="ai-card">
        <h3>Turn on AI search</h3>
        <p className="ai-note">
          Find files by what they mean, not only the words in them. Hunch downloads about 2.5 GB once:
          the AI libraries and Google's EmbeddingGemma model. After that everything runs offline, on this PC.
        </p>
        <div className="ai-actions">
          <button type="button" className="btn-primary" onClick={setup.start}>Turn on AI search</button>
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
          <button type="button" className="btn-ghost" onClick={setup.start}>Reinstall AI search</button>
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
