// Native dialogs. Only src/api/ may know about Tauri (tauri-migration.md §5.11).
import { ask, message, open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";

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

/** Choose a project .zip to unpack; null when cancelled. */
export async function pickZip(title: string): Promise<string | null> {
  const picked = await open({ multiple: false, title, filters: [{ name: "Zip", extensions: ["zip"] }] });
  return typeof picked === "string" ? picked : null;
}

/** The three-way question before the window closes with unsaved work. */
export async function askSaveBeforeQuit(text: string, labels: { save: string; discard: string; cancel: string }, title: string): Promise<"save" | "discard" | "cancel"> {
  const answer = await message(text, { title, kind: "warning", buttons: { yes: labels.save, no: labels.discard, cancel: labels.cancel } });
  return answer === labels.save || answer === "Yes" ? "save" : answer === labels.discard || answer === "No" ? "discard" : "cancel";
}

/** The window's own title (project name, with a mark while there are unsaved changes). */
export function setWindowTitle(title: string): void {
  document.title = title;
  void getCurrentWindow().setTitle(title).catch(() => {});
}

/**
 * Runs `decide` when the window is asked to close; it says whether the window may close.
 * Returns the function that stops listening.
 */
export async function onCloseRequested(decide: () => Promise<boolean>): Promise<() => void> {
  const win = getCurrentWindow();
  return win.onCloseRequested(async (event) => {
    event.preventDefault();
    if (await decide()) await win.destroy();
  });
}

/** Opens a file the program wrote (a compiled manuscript); the Rust side refuses anything but a known manuscript file. */
export async function openFile(path: string): Promise<void> {
  await invoke<void>("open_written_file", { path });
}

/** Opens a research note's attached file (or shows it in its folder if its type could run something). */
export async function openAttachment(id: string, name: string): Promise<void> {
  await invoke<void>("open_attachment", { id, name });
}
