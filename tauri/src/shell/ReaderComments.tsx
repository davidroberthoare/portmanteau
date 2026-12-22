import { api, type ImportedComments } from "../api";
import { pickFile } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";
import css from "./Shell.module.css";

/**
 * *File > Open a reader's comments…*: adds them, says what happened and goes to the
 * first chapter that has something new. Returns the comments that had no chapter left.
 */
export async function openReaderComments(): Promise<ImportedComments["missing"]> {
  const say = useUi.getState().say;
  const path = await pickFile(tr("Open a reader's comments"));
  if (!path) return [];
  try {
    const done = await api.reviewImport({ path });
    say(done.added + done.updated === 0
      ? trf("Nothing new from {reader}.", { reader: done.reader })
      : trf("{count} new comments from {reader}", { count: done.added + done.updated, reader: done.reader }));
    if (done.documents[0]) {
      const ui = useUi.getState();
      ui.select(done.documents[0]);
      ui.setView("write");
      ui.setChecksOpen(false);
      ui.setCommentsOpen(true);
    }
    return done.missing;
  } catch (e) {
    say((e as Error).message, true);
    return [];
  }
}

/** Comments whose chapter has since been deleted, shown so that nothing is lost unseen. */
export function MissingComments({ missing, onClose }: { missing: ImportedComments["missing"]; onClose: () => void }) {
  return (
    <Dialog title={tr("Comments on chapters you no longer have")} onClose={onClose}>
      <ul className={css.missing}>
        {missing.map((m, i) => (
          <li key={i}>
            <strong>{m.title || tr("Untitled")}</strong>
            <em>“{m.quote}”</em>
            <span>{m.text}</span>
          </li>
        ))}
      </ul>
      <div className={css.buttons}>
        <button type="button" className={css.primary} onClick={onClose}>{tr("Close")}</button>
      </div>
    </Dialog>
  );
}
