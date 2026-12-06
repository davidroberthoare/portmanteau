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

/** Choose a picture file (PNG or JPEG, the formats a document can print); null when cancelled. */
export async function pickImage(title: string, filter: string): Promise<string | null> {
  const picked = await open({ multiple: false, title, filters: [{ name: filter, extensions: ["png", "jpg", "jpeg"] }] });
  return typeof picked === "string" ? picked : null;
}

/** Opens a web address in the system browser. Only plain http(s) addresses are ever opened. */
export async function openWebAddress(url: string): Promise<boolean> {
  if (!/^https?:\/\/[^\s"'<>\\`]+$/i.test(url)) return false;
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
  return true;
}

/** Choose any file to attach; null when cancelled. */
export async function pickFile(title: string): Promise<string | null> {
  const picked = await open({ multiple: false, title });
  return typeof picked === "string" ? picked : null;
}
