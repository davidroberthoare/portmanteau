import { useMemo, useState } from "react";
import { api, type DocumentRow } from "../api";
import { pickSavePath } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";
import css from "./Shell.module.css";
import { fileSlug, shareableRows } from "./share";

/**
 * *File > Share with someone…*: who it is for and which chapters. The file it writes
 * holds only those chapters' text; the core decides what goes in (`review.create`).
 */
export function ShareDialog({ rows, title, onClose }: { rows: DocumentRow[]; title: string; onClose: () => void }) {
  const list = useMemo(() => shareableRows(rows), [rows]);
  const [reader, setReader] = useState("");
  const [message, setMessage] = useState("");
  const [chosen, setChosen] = useState(() => new Set(list.filter((r) => r.inDraft && r.row.kind !== "Folder" && r.row.include_in_export).map((r) => r.row.id)));
  const [busy, setBusy] = useState(false);
  const [canEdit, setCanEdit] = useState(false);
  const [whole, setWhole] = useState(false);
  const everything = canEdit && whole;
  const say = useUi((s) => s.say);

  const toggle = (ids: string[], on: boolean) => {
    const next = new Set(chosen);
    for (const id of ids) if (on) next.add(id); else next.delete(id);
    setChosen(next);
  };
  const share = async () => {
    setBusy(true);
    try {
      const start = `${fileSlug(title || tr("Untitled"))}-for-${fileSlug(reader)}.portmanteau.zip`;
      const path = await pickSavePath(tr("Save the copy to send"), start);
      if (!path) return;
      await api.reviewCreate({ reader, message, documents: everything ? [] : [...chosen], can_edit: canEdit, whole: everything, path });
      say(trf("Saved. Now send that file to {reader}.", { reader: reader.trim() }));
      onClose();
    } catch (e) {
      say((e as Error).message, true);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog title={tr("Share with someone")} onClose={onClose}>
      <form className={css.form} onSubmit={(e) => { e.preventDefault(); void share(); }}>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Their name")}</span>
          <input autoFocus value={reader} maxLength={200} onChange={(e) => setReader(e.target.value)} />
        </label>
        <fieldset className={css.choice}>
          <legend className={css.factLabel}>{tr("What can they do?")}</legend>
          <label><input type="radio" name="can" checked={!canEdit} onChange={() => setCanEdit(false)} /><span>{tr("Read and comment")}</span></label>
          <label><input type="radio" name="can" checked={canEdit} onChange={() => setCanEdit(true)} /><span>{tr("Edit (you choose which changes to keep)")}</span></label>
        </fieldset>
        {canEdit && (
          <fieldset className={css.choice}>
            <legend className={css.factLabel}>{tr("What do they get?")}</legend>
            <label><input type="radio" name="what" checked={!whole} onChange={() => setWhole(false)} /><span>{tr("Just the text of the chapters")}</span></label>
            <label><input type="radio" name="what" checked={whole} onChange={() => setWhole(true)} /><span>{tr("The whole project")}</span></label>
          </fieldset>
        )}
        {!everything && <fieldset className={css.shareList}>
          <legend className={css.factLabel}>{tr("Chapters to share")}</legend>
          {list.map(({ row, depth, texts }) => {
            const all = texts.length > 0 && texts.every((id) => chosen.has(id));
            const some = texts.some((id) => chosen.has(id));
            return (
              <label key={row.id} style={{ paddingLeft: depth * 16 }}>
                <input
                  type="checkbox"
                  checked={all}
                  disabled={texts.length === 0}
                  ref={(box) => { if (box) box.indeterminate = some && !all; }}
                  onChange={(e) => toggle(texts, e.target.checked)}
                />
                <span>{row.title || tr("Untitled")}</span>
              </label>
            );
          })}
        </fieldset>}
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Message (optional)")}</span>
          <textarea rows={3} value={message} maxLength={5000} onChange={(e) => setMessage(e.target.value)} />
        </label>
        <p className={css.muted}>{everything
          ? tr("They get your chapters, notes, research, characters and comments. Your history and statistics are not included.")
          : tr("Your notes, synopses, research, characters, history and comments are not included.")}</p>
        <div className={css.buttons}>
          <button type="button" onClick={onClose}>{tr("Cancel")}</button>
          <button type="submit" className={css.primary} disabled={busy || !reader.trim() || (!everything && chosen.size === 0)}>{tr("Save the file…")}</button>
        </div>
      </form>
    </Dialog>
  );
}
