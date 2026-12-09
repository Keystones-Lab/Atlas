import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface AppInfo {
  version: string;
  /** Keys of the registered Spotlight shortcut, such as ["Ctrl", "Win", "Space"]. */
  shortcut: string[] | null;
  autostart: boolean;
  ai_installed: boolean;
}

export function useAppInfo() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const reload = useCallback(async () => {
    try {
      setInfo(await invoke<AppInfo>("app_info"));
    } catch (error) {
      console.error("Failed to read app info", error);
    }
  }, []);
  useEffect(() => { void reload(); }, [reload]);

  const setAutostart = useCallback(async (enabled: boolean) => {
    try {
      const actual = await invoke<boolean>("set_autostart", { enabled });
      setInfo(prev => (prev ? { ...prev, autostart: actual } : prev));
    } catch (error) {
      console.error("Failed to change start at sign-in", error);
    }
  }, []);

  return { info, reload, setAutostart };
}

export interface SetupEvent {
  step: "python" | "environment" | "packages" | "done" | "error";
  message: string;
  detail: string | null;
  code: "no_python" | null;
}

/** Installs AI search and follows its progress. */
export function useAiSetup(onDone?: () => void) {
  const [event, setEvent] = useState<SetupEvent | null>(null);
  const running = event != null && event.step !== "done" && event.step !== "error";

  useEffect(() => {
    const unlisten = listen<SetupEvent>("ai-setup", e => {
      setEvent(e.payload);
      if (e.payload.step === "done") onDone?.();
    });
    return () => { void unlisten.then(fn => fn()); };
  }, [onDone]);

  const start = useCallback(async () => {
    setEvent({ step: "python", message: "Looking for Python", detail: null, code: null });
    try {
      await invoke("setup_ai");
    } catch (error) {
      setEvent({ step: "error", message: String(error), detail: null, code: null });
    }
  }, []);

  return { event, running, start };
}

const ONBOARDED = "hunch.onboarded";
export const onboarding = {
  done: () => localStorage.getItem(ONBOARDED) === "1",
  finish: () => localStorage.setItem(ONBOARDED, "1"),
};
