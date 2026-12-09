import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface SemanticStatus {
  state: "idle" | "loading" | "ready" | "unavailable";
  message: string | null;
  /** For "unavailable": "setup" when AI search is not installed yet. */
  code?: "setup" | "failed" | null;
  /** For "loading": the current step, such as "Downloading the AI model". */
  stage?: string | null;
  /** For "loading": progress of the step from 0 to 1, when known. */
  progress?: number | null;
}

/** Polls whether EmbeddingGemma is loaded. Fast while it may change, slow once settled. */
export function useSemanticStatus() {
  const [status, setStatus] = useState<SemanticStatus>({ state: "idle", message: null });
  const poke = useRef<() => void>(() => {});

  useEffect(() => {
    let timer = 0;
    let cancelled = false;
    async function poll() {
      window.clearTimeout(timer);
      let next: SemanticStatus["state"] = "idle";
      try {
        const value = await invoke<SemanticStatus>("semantic_status");
        next = value.state;
        if (!cancelled) setStatus(value);
      } catch {
        // Keep the last known status; try again later.
      }
      if (!cancelled) timer = window.setTimeout(poll, next === "ready" ? 30000 : next === "unavailable" ? 10000 : 700);
    }
    poke.current = () => void poll();
    void poll();
    return () => { cancelled = true; window.clearTimeout(timer); };
  }, []);

  /** Check again now, for example right after asking the model to start. */
  const refresh = useCallback(() => poke.current(), []);
  return { ...status, refresh };
}

export function needsSetup(status: SemanticStatus) {
  return status.state === "unavailable" && status.code === "setup";
}

export function semanticLabel(status: SemanticStatus) {
  switch (status.state) {
    case "ready":
      return "AI search on";
    case "loading":
      return status.progress != null
        ? `${status.stage ?? "Loading"} ${Math.round(status.progress * 100)}%`
        : "Starting AI search…";
    case "unavailable":
      return needsSetup(status) ? "Turn on AI search" : "Keyword search only";
    default:
      return "Keyword search";
  }
}

export function semanticTitle(status: SemanticStatus) {
  switch (status.state) {
    case "ready":
      return "EmbeddingGemma is loaded. Results combine meaning and exact keywords.";
    case "loading":
      return `${status.stage ?? "EmbeddingGemma is starting"}. Keyword results are shown until it is ready.`;
    case "unavailable":
      return needsSetup(status)
        ? "AI search is not installed yet. Click to set it up. Keyword search works in the meantime."
        : `AI search is off: ${status.message ?? "the model could not start"}. Keyword search still works.`;
    default:
      return "Keyword search is on.";
  }
}
