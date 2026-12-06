import { ChevronDown, ChevronRight, FileText, Folder } from "lucide-react";
import { useMemo } from "react";
import { buildTree, flatten } from "../binder/tree";
import type { DocumentRow } from "../api";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import css from "./Shell.module.css";

/** Read-only binder: shows the tree and selects a document; editing it comes in phase 2. */
export function Binder({ rows }: { rows: DocumentRow[] }) {
  const { selectedId, select, collapsed, toggleCollapsed } = useUi();
  const visible = useMemo(() => flatten(buildTree(rows), collapsed), [rows, collapsed]);
  return (
    <div role="tree" aria-label={tr("Binder")}>
      {visible.map(({ node, depth }) => {
        const { row } = node;
        const isFolder = node.children.length > 0 || row.kind === "Folder";
        return (
          <button key={row.id} role="treeitem" aria-selected={selectedId === row.id} className={css.row} style={{ paddingLeft: 8 + depth * 16 }} onClick={() => select(row.id)}>
            {isFolder ? (
              <span onClick={(e) => { e.stopPropagation(); toggleCollapsed(row.id); }} aria-label={collapsed.has(row.id) ? tr("Expand") : tr("Collapse")}>
                {collapsed.has(row.id) ? <ChevronRight size={14} /> : <ChevronDown size={14} />}
              </span>
            ) : null}
            {isFolder ? <Folder size={15} className={css.folderIcon} /> : <FileText size={15} className={css.rowWords} />}
            <span className={css.rowTitle}>{row.title || tr("Untitled")}</span>
            {!isFolder && <span className={css.rowWords}>{row.words}</span>}
          </button>
        );
      })}
    </div>
  );
}
