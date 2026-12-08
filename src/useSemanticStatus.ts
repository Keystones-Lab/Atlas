import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface SemanticStatus {
  state: "idle" | "loading" | "ready" | "unavailable";
  message: string | null;
}

/** Polls whether EmbeddingGemma is loaded. Fast while it may change, slow once settled. */
export function useSemanticStatus() {
  const [status, setStatus] = useState<SemanticStatus>({ state: "idle", message: null });

  useEffect(() => {
    let timer = 0;
    let cancelled = false;
    async function poll() {
      let next: SemanticStatus["state"] = "idle";
      try {
        const value = await invoke<SemanticStatus>("semantic_status");
        next = value.state;
        if (!cancelled) setStatus(value);
      } catch {
        // Keep the last known status; try again later.
      }
      if (!cancelled) timer = window.setTimeout(poll, next === "ready" ? 30000 : next === "unavailable" ? 15000 : 1500);
    }
    void poll();
    return () => { cancelled = true; window.clearTimeout(timer); };
  }, []);

  return status;
}

export const semanticLabel: Record<SemanticStatus["state"], string> = {
  idle: "Keyword search",
  loading: "Loading AI model…",
  ready: "AI search on",
  unavailable: "Keyword search only",
};

export function semanticTitle(status: SemanticStatus) {
  switch (status.state) {
    case "ready":
      return "EmbeddingGemma is loaded. Results combine meaning and exact keywords.";
    case "loading":
      return "EmbeddingGemma is starting. Keyword results are shown until it is ready.";
    case "unavailable":
      return `Meaning search is off: ${status.message ?? "the model could not start"}. Keyword search still works.`;
    default:
      return "Meaning search starts after the first index update.";
  }
}
