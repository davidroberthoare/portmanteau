// In-app updates (desktop only). Only src/api/ knows about the Tauri updater plugin. The plugin
// asks GitHub (releases/latest/download/latest.json) and checks the download's signature against
// the public key in tauri.conf.json; nothing about the writer or the project is sent.
import type { Update } from "@tauri-apps/plugin-updater";

/** A newer version, as the window shows it. */
export interface UpdateInfo { version: string; notes: string }

let pending: Update | null = null;

/** The web version updates by reloading the page; only the desktop app has an updater. */
export const updatesSupported = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Asks GitHub whether a newer version exists. Throws if it cannot be reached. */
export async function checkForUpdate(): Promise<UpdateInfo | null> {
  const { check } = await import("@tauri-apps/plugin-updater");
  pending = await check();
  return pending ? { version: pending.version, notes: pending.body ?? "" } : null;
}

/** Downloads and installs the version `checkForUpdate` found, then restarts. `progress` is 0 to 1. */
export async function installUpdate(progress: (done: number) => void): Promise<void> {
  if (!pending) throw new Error("No update has been found");
  let total = 0;
  let got = 0;
  await pending.downloadAndInstall((event) => {
    if (event.event === "Started") total = event.data.contentLength ?? 0;
    else if (event.event === "Progress") { got += event.data.chunkLength; if (total) progress(Math.min(1, got / total)); }
  });
  const { relaunch } = await import("@tauri-apps/plugin-process");
  await relaunch();
}
