// How the window reaches the Rust core. Desktop: Tauri's `invoke` and events (the default below).
// Web: `web/install.ts` swaps in a transport that talks to a Web Worker running the same core as
// WebAssembly (docs/web-build.md). Nothing outside src/api/ knows which one is in use.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Sent after any command that changed the project, whoever changed it (tauri-migration.md §5.3). */
export interface ProjectChanged {
  revision: number;
  command: string;
}

export interface Transport {
  /** One call to the core: `execute` or a named command (`app_info`, `settings_get`, …). */
  call<T>(name: string, args?: Record<string, unknown>): Promise<T>;
  /** Hear about project changes; returns the function that stops listening. */
  onProjectChanged(handler: (change: ProjectChanged) => void): Promise<() => void>;
  /** The address a picture or attachment is shown from: `path` is below the project's assets folder (`images/img-1.png`). */
  assetUrl(path: string): string;
  /** The projects kept in this browser (the web version only; the desktop opens folders). */
  projects?: {
    list(): Promise<{ id: string; title: string; updated: number; current: boolean }[]>;
    remove(id: string): Promise<void>;
  };
}

export const tauriTransport: Transport = {
  call: (name, args) => invoke(name, args),
  onProjectChanged: (handler) => listen<ProjectChanged>("project-changed", (event) => handler(event.payload)),
  assetUrl: (path) => `pm-asset://localhost/${path}`,
};

let current: Transport = tauriTransport;

export function useTransport(next: Transport): void {
  current = next;
}

export function transport(): Transport {
  return current;
}
