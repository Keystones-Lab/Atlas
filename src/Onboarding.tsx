import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import AiSearchCard from "./AiSearchCard";
import type { AppInfo, SetupEvent } from "./useAppInfo";
import type { SemanticStatus } from "./useSemanticStatus";

export function Keys({ keys, size = "md" }: { keys: string[]; size?: "md" | "lg" }) {
  return (
    <span className={`keys keys-${size}`}>
      {keys.map((key, i) => (
        <span key={key} className="keys-item">
          {i > 0 ? <span className="keys-plus" aria-hidden>+</span> : null}
          <kbd>{key}</kbd>
        </span>
      ))}
    </span>
  );
}

interface Props {
  initialStep?: number;
  roots: string[];
  documents: number;
  indexing: boolean;
  indexMessage: string | null;
  indexFraction: number | null;
  onIndex: () => void;
  status: SemanticStatus & { refresh: () => void };
  setup: { event: SetupEvent | null; running: boolean; start: () => void };
  info: AppInfo | null;
  setAutostart: (enabled: boolean) => Promise<void>;
  onClose: () => void;
}

const STEPS = ["Welcome", "Your files", "AI search", "Shortcut"];

export default function Onboarding(props: Props) {
  const { roots, documents, indexing, indexMessage, indexFraction, onIndex, status, setup, info, setAutostart, onClose } = props;
  const [step, setStep] = useState(props.initialStep ?? 0);
  const [autostart, setAutostartChoice] = useState(true);
  const [triedShortcut, setTriedShortcut] = useState(false);
  const shortcut = info?.shortcut ?? null;

  useEffect(() => {
    if (step !== 3) return;
    const unlisten = listen("spotlight-shown", () => setTriedShortcut(true));
    return () => { void unlisten.then(fn => fn()); };
  }, [step]);

  async function startIndexing() {
    await setAutostart(autostart);
    if (!indexing) onIndex();
    setStep(2);
  }

  return (
    <div className="onboarding" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
      <div className="onboarding-card">
        <div className="onboarding-top">
          <ol className="onboarding-steps" aria-label="Setup steps">
            {STEPS.map((name, i) => (
              <li key={name} className={i === step ? "is-current" : i < step ? "is-done" : undefined}>
                {name}
              </li>
            ))}
          </ol>
          {step < 3 ? (
            <button type="button" className="onboarding-skip" onClick={onClose}>Skip setup</button>
          ) : null}
        </div>

        {step === 0 ? (
          <section className="onboarding-body is-welcome">
            <img src="/hunch.svg" alt="" width={72} height={72} className="onboarding-mark" />
            <h2 id="onboarding-title">Find the file you half remember.</h2>
            <p className="onboarding-lead">
              Describe what was in it, the way you would to a friend. Hunch searches inside your
              documents, photos and recordings, and everything stays on this PC.
            </p>
            <ul className="onboarding-points">
              <li><strong>Search by meaning.</strong> "how do I fix a leaking sink" finds the note about a dripping tap.</li>
              <li><strong>Or by exact words.</strong> Invoice numbers, error codes and names match character for character.</li>
              <li><strong>Private.</strong> No account and no cloud. Nothing leaves your computer.</li>
            </ul>
            <div className="onboarding-actions">
              <button type="button" className="btn-primary btn-large" onClick={() => setStep(1)}>Get started</button>
            </div>
          </section>
        ) : null}

        {step === 1 ? (
          <section className="onboarding-body">
            <h2 id="onboarding-title">Hunch will read these folders</h2>
            <p className="onboarding-lead">
              It reads the text, pages and slides inside your files to build a private index on this PC.
              Your files are never moved or changed. After the first run, only new and changed files are read.
            </p>
            {roots.length > 0 ? (
              <ul className="onboarding-folders">
                {roots.map(root => <li key={root} title={root}>{root}</li>)}
              </ul>
            ) : (
              <p className="onboarding-muted">Finding your folders…</p>
            )}
            <label className="onboarding-check">
              <input type="checkbox" checked={autostart} onChange={e => setAutostartChoice(e.target.checked)} />
              <span>
                <strong>Start Hunch when I sign in</strong>
                <span>It opens minimized, so search is ready the moment you need it.</span>
              </span>
            </label>
            <div className="onboarding-actions">
              <button type="button" className="btn-ghost" onClick={() => setStep(0)}>Back</button>
              <button type="button" className="btn-primary btn-large" onClick={() => void startIndexing()}>
                {documents > 0 ? "Update and continue" : "Start indexing"}
              </button>
            </div>
          </section>
        ) : null}

        {step === 2 ? (
          <section className="onboarding-body">
            <h2 id="onboarding-title">Search by meaning</h2>
            <p className="onboarding-lead">
              Keyword search is ready now. AI search adds understanding: it finds files that talk
              about the same thing in different words, and looks inside photos and recordings.
            </p>
            <AiSearchCard status={status} setup={setup} />
            <div className="onboarding-index">
              <span className={indexing ? "onboarding-dot is-live" : "onboarding-dot"} aria-hidden />
              <span className="onboarding-index-text">
                {indexing ? indexMessage ?? "Reading your files…" : documents > 0 ? `${documents.toLocaleString()} files indexed` : "Indexing will start in a moment"}
              </span>
              {indexing && indexFraction != null ? (
                <span className="onboarding-index-pct">{Math.round(indexFraction * 100)}%</span>
              ) : null}
            </div>
            <div className="onboarding-actions">
              <button type="button" className="btn-ghost" onClick={() => setStep(1)}>Back</button>
              <button type="button" className="btn-primary btn-large" onClick={() => setStep(3)}>
                {status.state === "ready" || status.state === "loading" || setup.running ? "Continue" : "Continue without AI"}
              </button>
            </div>
          </section>
        ) : null}

        {step === 3 ? (
          <section className="onboarding-body is-shortcut">
            <h2 id="onboarding-title">{triedShortcut ? "That's it." : "Open Hunch from any app"}</h2>
            {shortcut ? (
              <>
                <div className={triedShortcut ? "onboarding-keys is-done" : "onboarding-keys"}>
                  <Keys keys={shortcut} size="lg" />
                </div>
                <p className="onboarding-lead">
                  {triedShortcut
                    ? "Type what you remember, use the arrow keys to pick a result, and press Enter to open it. Esc closes the search."
                    : "Try it now. The search bar opens on top of whatever you are doing, even when Hunch is minimized."}
                </p>
              </>
            ) : (
              <p className="onboarding-lead">
                Another app is using Hunch's shortcuts, so open search from the dashboard instead.
              </p>
            )}
            <div className="onboarding-actions">
              <button type="button" className="btn-ghost" onClick={() => setStep(2)}>Back</button>
              <button type="button" className="btn-primary btn-large" onClick={onClose}>
                {triedShortcut || !shortcut ? "Start using Hunch" : "Skip, I'll try it later"}
              </button>
            </div>
          </section>
        ) : null}
      </div>
    </div>
  );
}
