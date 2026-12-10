import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface SearchHit {
  chunk_id: number | null;
  path: string;
  name: string;
  snippet: string;
  line_start: number | null;
  line_end: number | null;
  page_number: number | null;
  slide_number: number | null;
  file_type: string;
  location: string;
}

// A slow model load can outlast many keystrokes. Keep only the newest waiting query.
export function useFileSearch(query: string, revision = 0) {
  const key = query.trim();
  const [result, setResult] = useState<{
    key: string; revision: number; hits: SearchHit[]; error?: string;
  } | null>(null);
  const running = useRef(false);
  const pending = useRef<(() => Promise<void>) | null>(null);

  useEffect(() => {
    // An emptied search box starts over: the next query shouldn't show the
    // previous query's results while it runs.
    if (!key) {
      setResult(null);
      return;
    }
    let current = true;
    async function search() {
      running.current = true;
      try {
        const hits = await invoke<SearchHit[]>("search_files", { query: key });
        if (current) setResult({ key, revision, hits });
      } catch (error) {
        if (current) setResult({ key, revision, hits: [], error: String(error) });
      } finally {
        running.current = false;
        const next = pending.current;
        pending.current = null;
        if (next) void next();
      }
    }
    const timer = window.setTimeout(() => {
      if (running.current) pending.current = search;
      else void search();
    }, 220);
    return () => {
      current = false;
      pending.current = null;
      window.clearTimeout(timer);
    };
  }, [key, revision]);

  const fresh = key && result?.key === key && result.revision === revision ? result : null;
  // While a new query runs, keep showing the previous results (marked stale)
  // instead of flashing an empty list on every keystroke.
  const shown = fresh ?? (key ? result : null);
  return {
    hits: shown?.hits ?? [],
    searching: Boolean(key && !fresh),
    stale: Boolean(key && !fresh && shown),
    error: fresh?.error,
  };
}
