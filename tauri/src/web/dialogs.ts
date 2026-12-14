// The web version of the dialogs: the browser's own, plus file inputs and downloads.
import type { Dialogs } from "../api/dialogs";
import { tr } from "../i18n";
import { pickUpload } from "./files";

export const webDialogs: Dialogs = {
  // Pictures and attached files need the file layer of the core to move off the disk first
  // (docs/web-build.md, step 3); the buttons that use them are hidden until then.
  files: false,
  // "Open a project folder" is a project zip here.
  pickProjectFolder: () => pickUpload(".zip,application/zip"),
  // Nothing to choose: a save is a download, and the name is the suggestion.
  pickSavePath: async (_title, start) => start.split(/[\\/]/).filter(Boolean).pop() ?? "project",
  confirm: async (text) => window.confirm(text),
  pickImage: async () => null,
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
  openAttachment: async () => { throw new Error(tr("Pictures and attached files are not available in the browser version yet")); },
  onFilesDropped: () => () => {},
};
