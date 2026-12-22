import { useEffect, useState } from "react";
import { api, type DocumentRow, type ProjectInfo, type ReviewInfo } from "../api";
import { confirm } from "../api/dialogs";
import { ProseEditor } from "../editor/ProseEditor";
import { tr, trf } from "../i18n";
import { useHelp } from "../state/help";
import { useUi } from "../state/ui";
import logo from "../../src-tauri/icons/64x64.png";
import type { projectActions } from "./projectActions";
import { sendBack } from "./SentBack";
import { shareableRows } from "./share";
import css from "./Shell.module.css";
import { Toast } from "./Toast";

/**
 * What someone sent a copy to sees: the chapters, the text and the comments. The core
 * refuses every other change (`review::refusal`), so this only has to stay out of the way.
 */
export function ReviewShell({ info, review, rows, actions, onProjects }: { info: ProjectInfo; review: ReviewInfo; rows: DocumentRow[]; actions: ReturnType<typeof projectActions>; onProjects?: () => void }) {
  const selectedId = useUi((s) => s.selectedId);
  const select = useUi((s) => s.select);
  const say = useUi((s) => s.say);
  const showHelp = useHelp((s) => s.show);
  // Folders with nothing to read are left out.
  const list = shareableRows(rows).filter((r) => r.texts.length > 0);
  const chapters = list.filter((r) => r.row.kind !== "Folder").map((r) => r.row);
  const selected = chapters.find((r) => r.id === selectedId) ?? chapters[0] ?? null;
  // Whether what is here now has gone back; a new comment means it has not.
  const comments = chapters.reduce((sum, row) => sum + row.open_comments, 0);
  const [sent, setSent] = useState(false);
  useEffect(() => setSent(false), [comments]);
  const finish = async () => {
    if (!sent && (comments > 0 || (info.dirty && !info.path))
      && !(await confirm(tr("You have not sent your comments back yet. Close this copy anyway?"), tr("Close anyway"), tr("Cancel"), tr("Finished commenting")))) return;
    await api.copyClose().catch((e: Error) => say(e.message, true));
  };
  // Comments are kept as they are made, when the copy has a folder to keep them in.
  useEffect(() => {
    if (info.dirty && info.path) void api.projectSave({}).catch((e: Error) => say(e.message, true));
  }, [info.dirty, info.path, say]);

  return (
    <div className={`${css.shell} ${css.reviewShell}`}>
      <header className={css.topbar}>
        <img className={css.brand} src={logo} alt="Portmanteau" title="Portmanteau" width={26} height={26} />
        <strong>{info.title || tr("Untitled")}</strong>
        <span className={css.muted}>{trf("Copy for {reader} to comment on", { reader: review.reader })}</span>
        <span className={css.spacer} />
        {!info.path && <button type="button" className={css.pagedToggle} onClick={() => void actions.save()}>{tr("Save")}</button>}
        <button type="button" className={css.pagedToggle} onClick={() => showHelp("reader")}>{tr("How sharing works")}</button>
        <button type="button" className={css.reviewSend} onClick={() => void sendBack(info).then((done) => done && setSent(true))}>{tr("Send comments back")}</button>
        {/* In the browser, "Projects in this browser…" is the way out. */}
        {!onProjects && <button type="button" className={css.pagedToggle} onClick={() => void finish()}>{tr("Finished commenting")}</button>}
        {onProjects && <button type="button" className={css.pagedToggle} onClick={onProjects}>{tr("Projects in this browser…")}</button>}
        <button type="button" className={css.pagedToggle} onClick={() => void actions.openZip()}>{tr("Open project zip…")}</button>
      </header>
      <div className={css.body}>
        <nav className={`${css.panel} ${css.reviewList}`} aria-label={tr("Chapters")}>
          {list.map(({ row, depth }) => (row.kind === "Folder" ? (
            <div key={row.id} className={css.reviewFolder} style={{ paddingLeft: depth * 12 }}>{row.title}</div>
          ) : (
            <button key={row.id} type="button" aria-current={selected?.id === row.id || undefined} style={{ paddingLeft: depth * 12 + 6 }} onClick={() => select(row.id)}>
              <span>{row.title || tr("Untitled")}</span>
              {row.open_comments > 0 && <span className={css.commentCount}>{row.open_comments}</span>}
            </button>
          )))}
        </nav>
        <main className={`${css.centre} ${css.reviewMain}`}>
          {review.message && <p className={css.reviewMessage}>{review.message}</p>}
          {selected && <ProseEditor key={selected.id} docId={selected.id} readOnly />}
        </main>
      </div>
      <Toast />
    </div>
  );
}
