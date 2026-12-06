// Native dialogs. Only src/api/ may know about Tauri (tauri-migration.md §5.11).
import { ask, open, save } from "@tauri-apps/plugin-dialog";

/** Choose a project folder; null when cancelled. */
export async function pickProjectFolder(title: string): Promise<string | null> {
  const picked = await open({ directory: true, multiple: false, title });
  return typeof picked === "string" ? picked : null;
}

/** Choose where to save; `start` is the suggested path. Null when cancelled. */
export function pickSavePath(title: string, start: string): Promise<string | null> {
  return save({ title, defaultPath: start });
}

/** Asks a yes/no question in a native dialog. */
export function confirm(message: string, yes: string, no: string, title: string): Promise<boolean> {
  return ask(message, { title, okLabel: yes, cancelLabel: no, kind: "warning" });
}
