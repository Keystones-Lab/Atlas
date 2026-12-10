import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface Settings {
  /** Folders Hunch reads, with everything inside them. */
  roots: string[];
  /** Folder names skipped wherever they are (node_modules), or whole paths (D:\Games). */
  excludes: string[];
  /** Index changes as they happen, without clicking Update. */
  watch: boolean;
  /** Read text in pictures and scanned PDFs with Windows OCR. */
  ocr: boolean;
}

export interface IndexState {
  running: boolean;
  paused: boolean;
  watching: boolean;
}

/** Hunch's indexing settings and whether indexing is running, paused or watching. */
export function useSettings() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [state, setState] = useState<IndexState>({ running: false, paused: false, watching: false });

  useEffect(() => {
    let cancelled = false;
    const offSettings = listen<Settings>("settings-changed", e => setSettings(e.payload));
    const offState = listen<IndexState>("index-state", e => setState(e.payload));
    void Promise.all([offSettings, offState]).then(async () => {
      try {
        const [s, st] = await Promise.all([invoke<Settings>("get_settings"), invoke<IndexState>("index_state")]);
        if (!cancelled) {
          setSettings(s);
          setState(st);
        }
      } catch (error) {
        console.error("Failed to read settings", error);
      }
    });
    return () => {
      cancelled = true;
      void offSettings.then(fn => fn());
      void offState.then(fn => fn());
    };
  }, []);

  const save = useCallback(async (next: Settings) => {
    setSettings(next);
    try {
      setSettings(await invoke<Settings>("save_settings", { settings: next }));
    } catch (error) {
      console.error("Failed to save settings", error);
      setSettings(await invoke<Settings>("get_settings"));
    }
  }, []);

  const addFolder = useCallback(async () => {
    const folder = await invoke<string | null>("pick_folder");
    return folder;
  }, []);

  const setPaused = useCallback(async (paused: boolean) => {
    setState(await invoke<IndexState>("set_paused", { paused }));
  }, []);

  return { settings, state, save, addFolder, setPaused };
}

export type SettingsApi = ReturnType<typeof useSettings>;
