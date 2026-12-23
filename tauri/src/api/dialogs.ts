// Native dialogs and the window. Only src/api/ may know about Tauri (tauri-migration.md §5.11).
// Like the transport, this is a seam: the desktop implementation is below, and the web version
// installs one made of page dialogs and file inputs (`web/install.ts`, docs/web-build.md).
import { ask, message, open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { invoke } from "@tauri-apps/api/core";

export interface Dialogs {
  /** Choose a project folder; null when cancelled. */
  pickProjectFolder(title: string): Promise<string | null>;
  /** Choose where to save; `start` is the suggested path. Null when cancelled. */
  pickSavePath(title: string, start: string): Promise<string | null>;
  /** Asks a yes/no question. */
  confirm(message: string, yes: string, no: string, title: string): Promise<boolean>;
  /** Choose a picture file (PNG or JPEG, the formats a document can print); null when cancelled. */
  pickImage(title: string, filter: string): Promise<string | null>;
  /** Opens a web address in the system browser. Only plain http(s) addresses are ever opened. */
  openWebAddress(url: string): Promise<boolean>;
  /** Choose any file to attach; null when cancelled. */
  pickFile(title: string): Promise<string | null>;
  /** Choose a project .zip to unpack; null when cancelled. */
  pickZip(title: string): Promise<string | null>;
  /** The three-way question before the window closes with unsaved work. */
  askSaveBeforeQuit(text: string, labels: { save: string; discard: string; cancel: string }, title: string): Promise<"save" | "discard" | "cancel">;
  /** The window's own title (project name, with a mark while there are unsaved changes). */
  setWindowTitle(title: string): void;
  /** Runs `decide` when the window is asked to close; it says whether the window may close. Returns the function that stops listening. */
  onCloseRequested(decide: () => Promise<boolean>): Promise<() => void>;
  /** Opens a file the program wrote (a compiled manuscript). */
  openFile(path: string): Promise<void>;
  /** The print dialog for the page as it prints. */
  print(): Promise<void>;
  /** Saves a CSV file the writer names: `write` puts it at a path, `text` is for a download. Returns where it went, or null when cancelled. */
  saveCsv(title: string, name: string, write: (path: string) => Promise<unknown>, text: string): Promise<string | null>;
  /** Opens a research note's attached file. */
  openAttachment(id: string, name: string): Promise<void>;
  /** Files dropped on the window; returns the function that stops listening. */
  onFilesDropped(handler: (paths: string[]) => void): () => void;
  /** Whether pictures and attached files can be used here (the web version cannot yet). */
  readonly files: boolean;
}

const tauriDialogs: Dialogs = {
  files: true,
  async pickProjectFolder(title) {
    const picked = await open({ directory: true, multiple: false, title });
    return typeof picked === "string" ? picked : null;
  },
  pickSavePath: (title, start) => save({ title, defaultPath: start }),
  confirm: (text, yes, no, title) => ask(text, { title, okLabel: yes, cancelLabel: no, kind: "warning" }),
  async pickImage(title, filter) {
    const picked = await open({ multiple: false, title, filters: [{ name: filter, extensions: ["png", "jpg", "jpeg"] }] });
    return typeof picked === "string" ? picked : null;
  },
  async openWebAddress(url) {
    if (!/^https?:\/\/[^\s"'<>\\`]+$/i.test(url)) return false;
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
    return true;
  },
  async pickFile(title) {
    const picked = await open({ multiple: false, title });
    return typeof picked === "string" ? picked : null;
  },
  async pickZip(title) {
    const picked = await open({ multiple: false, title, filters: [{ name: "Zip", extensions: ["zip"] }] });
    return typeof picked === "string" ? picked : null;
  },
  async askSaveBeforeQuit(text, labels, title) {
    const answer = await message(text, { title, kind: "warning", buttons: { yes: labels.save, no: labels.discard, cancel: labels.cancel } });
    return answer === labels.save || answer === "Yes" ? "save" : answer === labels.discard || answer === "No" ? "discard" : "cancel";
  },
  setWindowTitle(title) {
    document.title = title;
    void getCurrentWindow().setTitle(title).catch(() => {});
  },
  async onCloseRequested(decide) {
    const win = getCurrentWindow();
    return win.onCloseRequested(async (event) => {
      event.preventDefault();
      if (await decide()) await win.destroy();
    });
  },
  // The Rust side refuses anything but a known manuscript file.
  openFile: (path) => invoke<void>("open_written_file", { path }),
  openAttachment: (id, name) => invoke<void>("open_attachment", { id, name }),
  print: () => invoke<void>("print_window"),
  async saveCsv(title, name, write) {
    const path = await save({ title, defaultPath: name, filters: [{ name: "CSV", extensions: ["csv"] }] });
    if (path) await write(path);
    return path;
  },
  onFilesDropped(handler) {
    const stop = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "drop") handler(e.payload.paths);
    });
    return () => void stop.then((f) => f());
  },
};

let current: Dialogs = tauriDialogs;

export function useDialogs(next: Dialogs): void {
  current = next;
}

export const dialogs = (): Dialogs => current;

export const pickProjectFolder = (title: string) => current.pickProjectFolder(title);
export const pickSavePath = (title: string, start: string) => current.pickSavePath(title, start);
export const confirm = (text: string, yes: string, no: string, title: string) => current.confirm(text, yes, no, title);
export const pickImage = (title: string, filter: string) => current.pickImage(title, filter);
export const openWebAddress = (url: string) => current.openWebAddress(url);
export const pickFile = (title: string) => current.pickFile(title);
export const pickZip = (title: string) => current.pickZip(title);
export const askSaveBeforeQuit = (...a: Parameters<Dialogs["askSaveBeforeQuit"]>) => current.askSaveBeforeQuit(...a);
export const setWindowTitle = (title: string) => current.setWindowTitle(title);
export const onCloseRequested = (decide: () => Promise<boolean>) => current.onCloseRequested(decide);
export const openFile = (path: string) => current.openFile(path);
export const openAttachment = (id: string, name: string) => current.openAttachment(id, name);
export const printPage = () => current.print();
export const saveCsv = (...a: Parameters<Dialogs["saveCsv"]>) => current.saveCsv(...a);
export const onFilesDropped = (handler: (paths: string[]) => void) => current.onFilesDropped(handler);
/** Whether pictures and attached files can be used in this build. */
export const filesAvailable = () => current.files;
