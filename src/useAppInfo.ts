import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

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

/** Turns on AI search: downloads the model once, then loads it. Progress comes
 *  from the semantic status, which polls while the download runs. */
export function useAiSetup(refresh: () => void) {
  const start = useCallback(async () => {
    try {
      await invoke("setup_ai");
    } finally {
      refresh();
    }
  }, [refresh]);
  const cancel = useCallback(async () => {
    await invoke("cancel_ai_setup");
    refresh();
  }, [refresh]);
  return { start, cancel };
}

export type AiSetup = ReturnType<typeof useAiSetup>;

const ONBOARDED = "hunch.onboarded";
export const onboarding = {
  done: () => localStorage.getItem(ONBOARDED) === "1",
  finish: () => localStorage.setItem(ONBOARDED, "1"),
};
