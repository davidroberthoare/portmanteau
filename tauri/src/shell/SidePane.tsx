import { PagedDocument } from "../preview/PagedDocument";
import { ProseEditor } from "../editor/ProseEditor";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import type { DocumentRow } from "../api/types/DocumentRow";
import css from "./Shell.module.css";

/**
 * A second writing page beside the main one. Split view (Write) lets you pick any document;
 * the pinned editor keeps the selected document beside another page. Two editors on one text
 * would overwrite each other's saves, so the same document is shown as read-only pages.
 */
export function SidePane({ rows, mainId, split }: { rows: DocumentRow[]; mainId: string | null; split: boolean }) {
  const { splitDoc, setSplitDoc, splitWidth } = useUi();
  const choices = rows.filter((r) => r.kind !== "Folder");
  const id = split ? (splitDoc && choices.some((r) => r.id === splitDoc) ? splitDoc : mainId) : mainId;
  const same = id === mainId && split;
  return (
    <aside className={css.sidePane} data-sidepane aria-label={split ? tr("Split view") : tr("Editor")} style={split && splitWidth > 0 ? { flex: "none", width: splitWidth } : undefined}>
      {split && (
        <div className={css.sideHead}>
          <select aria-label={tr("Document in the split view")} value={splitDoc ?? ""} onChange={(e) => setSplitDoc(e.target.value || null)}>
            <option value="">{tr("Same as the main editor")}</option>
            {choices.map((r) => <option key={r.id} value={r.id}>{r.title || tr("Untitled")}</option>)}
          </select>
        </div>
      )}
      {id && (same ? <PagedDocument docId={id} onPick={() => setSplitDoc(null)} /> : <ProseEditor docId={id} side />)}
    </aside>
  );
}
