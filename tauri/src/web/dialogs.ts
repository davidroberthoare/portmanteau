// The web version of the dialogs: the browser's own, plus file inputs and downloads.
import type { Dialogs } from "../api/dialogs";
import { tr } from "../i18n";
import { assetBytes } from "./client";
import { download, pickUpload, registerUpload } from "./files";

export const webDialogs: Dialogs = {
  files: true,
  // "Open a project folder" is a project zip here.
  pickProjectFolder: () => pickUpload(".zip,application/zip"),
  // Nothing to choose: a save is a download, and the name is the suggestion.
  pickSavePath: async (_title, start) => start.split(/[\\/]/).filter(Boolean).pop() ?? "project",
  confirm: async (text) => window.confirm(text),
  pickImage: () => pickUpload(".png,.jpg,.jpeg,image/png,image/jpeg"),
  async openWebAddress(url) {
    if (!/^https?:\/\/[^\s"'<>\\`]+$/i.test(url)) return false;
    window.open(url, "_blank", "noopener,noreferrer");
    return true;
  },
  pickFile: () => pickUpload(""),
  pickZip: () => pickUpload(".zip,application/zip"),
  // Everything is kept in the browser as you type, so there is nothing to ask when the tab closes.
  askSaveBeforeQuit: async () => "discard",
  setWindowTitle(title) {
    document.title = title;
  },
  onCloseRequested: async () => () => {},
  // A compiled file was already offered as a download.
  openFile: async () => {},
  print: async () => window.print(),
  async saveCsv(_title, name, _write, text) {
    download(name, `\ufeff${text}`, "text/csv;charset=utf-8");
    return name;
  },
  // A research attachment is offered as a download.
  async openAttachment(id, name) {
    const bytes = await assetBytes(`assets/research/${id.replace(/[^\p{L}\p{N}_-]/gu, "-")}/${name}`);
    if (!bytes) throw new Error(tr("That file is no longer available; choose it again"));
    download(name, bytes);
  },
  onFilesDropped(handler) {
    const over = (e: DragEvent) => { if (e.dataTransfer?.types.includes("Files")) e.preventDefault(); };
    const drop = (e: DragEvent) => {
      const files = [...(e.dataTransfer?.files ?? [])];
      if (!files.length) return;
      e.preventDefault();
      handler(files.map(registerUpload));
    };
    window.addEventListener("dragover", over);
    window.addEventListener("drop", drop);
    return () => { window.removeEventListener("dragover", over); window.removeEventListener("drop", drop); };
  },
};
