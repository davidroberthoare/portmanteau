import { api } from "../api";
import type { ExportResult } from "../api";
import { openFile, pickProjectFolder } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";

/**
 * Compile to `folder`, or with none into the project's own `exports` folder. A project that
 * has not been saved has no folder, so ask; `null` means the writer cancelled.
 */
export async function runCompile(format: string, folder: string): Promise<ExportResult | null> {
  let to = folder;
  if (!to && !(await api.projectInfo()).path) {
    to = (await pickProjectFolder(tr("Where should the file go?"))) ?? "";
    if (!to) return null;
  }
  return api.exportRun(format, to || undefined);
}

/** The notice after a compile: how many words, and the written file as a link that opens it. */
export function saidCompiled(r: ExportResult) {
  const file = r.files[0] ?? r.path;
  const more = r.files.length > 1 ? ` (+${r.files.length - 1})` : "";
  useUi.getState().say(trf("Compiled {format}: {n} words", { format: r.format, n: r.words }), false, {
    label: file + more,
    run: () => void openFile(file).catch((e: Error) => useUi.getState().say(`${tr("Could not open the file")}: ${e.message}`, true)),
  });
}
