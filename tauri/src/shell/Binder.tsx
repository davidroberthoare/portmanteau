import * as Icon from "./icons";
import { useEffect, useMemo, useState } from "react";
import { buildTree, flatten } from "../binder/tree";
import { movePayload, zoneFor, type Zone } from "../binder/drop";
import { api } from "../api";
import type { DocumentRow } from "../api";
import { confirm } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./Shell.module.css";

const FIXED = (r: DocumentRow) => r.parent === null && r.kind === "Folder";
const isScript = (r?: DocumentRow) => r?.medium === "Screenplay" || r?.medium === "StagePlay" || r?.medium === "TvScript";

function kindLabel(kind: string): string {
  switch (kind) {
    case "Novel": return tr("Novel");
    case "Film": return tr("Film");
    case "Television": return tr("Television");
    case "Theatre": return tr("Theatre");
    default: return tr("Mixed media");
  }
}

/** The binder: tree, create, move (menu or drag and drop), snapshot, include/exclude, delete with undo. */
export function Binder({ rows, kind }: { rows: DocumentRow[]; kind?: string }) {
  const { selectedId, select, collapsed, toggleCollapsed, say, setView } = useUi();
  const visible = useMemo(() => flatten(buildTree(rows), collapsed), [rows, collapsed]);
  const [menu, setMenu] = useState<{ row: DocumentRow; x: number; y: number } | null>(null);
  const [drag, setDrag] = useState<string | null>(null);
  const [over, setOver] = useState<{ id: string; zone: Zone } | null>(null);
  const selected = rows.find((r) => r.id === selectedId);
  const fail = (e: Error) => say(e.message, true);

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    window.addEventListener("click", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", close);
    };
  }, [menu]);

  /** New things go into the selected folder, else next to the selected document, else the top of the Draft. */
  const create = (folder: boolean, near?: DocumentRow) => {
    const at = near ?? selected;
    const parent = at ? (at.kind === "Folder" ? at.id : (at.parent ?? undefined)) : undefined;
    const script = isScript(at);
    void api
      .documentCreate({ parent, kind: folder ? "Folder" : script ? "Scene" : "Chapter", medium: script ? at?.medium : "Prose" })
      .then(({ id }) => {
        if (parent) useUi.setState((s) => ({ collapsed: new Set([...s.collapsed].filter((c) => c !== parent)) }));
        select(id);
      }, fail);
  };

  const remove = async (row: DocumentRow) => {
    const ok = await confirm(trf("Delete “{title}” and everything inside it?", { title: row.title || tr("Untitled") }), tr("Delete"), tr("Cancel"), tr("Delete"));
    if (!ok) return;
    try {
      const { removed } = await api.documentDelete({ id: row.id });
      if (selectedId === row.id) select(null);
      say(tr("Deleted"), false, { label: tr("Undo"), run: () => void api.documentRestore({ documents: removed }).then(() => select(row.id), fail) });
    } catch (e) {
      fail(e as Error);
    }
  };

  const drop = (target: DocumentRow, zone: Zone) => {
    const payload = drag ? movePayload(rows, drag, target.id, zone) : null;
    setDrag(null);
    setOver(null);
    if (payload) void api.documentMove(payload as Parameters<typeof api.documentMove>[0]).catch(fail);
  };

  const item = (label: string, run: () => void, disabled = false) => (
    <button type="button" role="menuitem" disabled={disabled} onClick={() => { setMenu(null); run(); }}>{label}</button>
  );

  return (
    <>
      <div className={css.binderTools}>
        <button type="button" onClick={() => create(false)}>{tr("New document")}</button>
        <button type="button" onClick={() => create(true)}>{tr("New folder")}</button>
      </div>
      {kind && <p className={css.binderKind}>{kindLabel(kind)}</p>}
      {visible.length === 0 && (
        <div className={css.empty}>
          <p>{tr("Nothing here yet")}</p>
          <button type="button" onClick={() => create(false)}>{tr("Create the first chapter")}</button>
        </div>
      )}
      <div role="tree" aria-label={tr("Binder")}>
        {visible.map(({ node, depth }) => {
          const { row } = node;
          const isFolder = node.children.length > 0 || row.kind === "Folder";
          const hint = over?.id === row.id ? (over.zone === "before" ? css.dropBefore : over.zone === "after" ? css.dropAfter : css.dropInto) : "";
          return (
            <button
              key={row.id}
              role="treeitem"
              aria-selected={selectedId === row.id}
              className={`${css.row} ${hint} ${row.include_in_export ? "" : css.excluded}`}
              style={{ paddingLeft: 8 + depth * 16 }}
              draggable={!FIXED(row)}
              onDragStart={(e) => { setDrag(row.id); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", row.id); }}
              onDragEnd={() => { setDrag(null); setOver(null); }}
              onDragOver={(e) => {
                if (!drag) return;
                const box = e.currentTarget.getBoundingClientRect();
                const zone = zoneFor(e.clientY - box.top, box.height, isFolder);
                if (!movePayload(rows, drag, row.id, zone)) return setOver(null);
                e.preventDefault();
                setOver({ id: row.id, zone });
              }}
              onDrop={(e) => { e.preventDefault(); if (over?.id === row.id) drop(row, over.zone); }}
              onClick={() => select(row.id)}
              onDoubleClick={() => setView("write")}
              onContextMenu={(e) => { e.preventDefault(); select(row.id); setMenu({ row, x: e.clientX, y: e.clientY }); }}
            >
              {isFolder ? (
                <span onClick={(e) => { e.stopPropagation(); toggleCollapsed(row.id); }} aria-label={collapsed.has(row.id) ? tr("Expand") : tr("Collapse")}>
                  {collapsed.has(row.id) ? <Icon.ChevronRight size={14} /> : <Icon.ChevronDown size={14} />}
                </span>
              ) : null}
              {isFolder ? <Icon.Folder size={16} className={css.folderIcon} /> : <Icon.Document size={16} className={css.rowWords} />}
              <span className={css.rowTitle}>{row.title || tr("Untitled")}</span>
              {!row.include_in_export && <span className={css.rowWords}>{tr("(excluded)")}</span>}
              {!isFolder && <span className={css.rowWords}>{row.words}</span>}
            </button>
          );
        })}
      </div>
      <p className={css.binderKind}>{tr("Collections")}</p>
      <button type="button" className={css.row} onClick={() => setView("corkboard")}><Icon.Corkboard size={16} className={css.rowWords} /><span className={css.rowTitle}>{tr("Corkboard")}</span></button>
      <button type="button" className={css.row} onClick={() => setView("research")}><Icon.Research size={16} className={css.rowWords} /><span className={css.rowTitle}>{tr("Research notes")}</span></button>
      {menu && (
        <div className={css.contextMenu} role="menu" style={{ left: menu.x, top: menu.y }} onClick={(e) => e.stopPropagation()}>
          {menu.row.kind !== "Folder" && item(tr("Open"), () => setView("write"))}
          {item(tr("New document"), () => create(false, menu.row))}
          {item(tr("New folder"), () => create(true, menu.row))}
          <hr />
          {item(tr("Move up"), () => void api.documentMove({ id: menu.row.id, direction: "up" }).catch(fail), FIXED(menu.row))}
          {item(tr("Move down"), () => void api.documentMove({ id: menu.row.id, direction: "down" }).catch(fail), FIXED(menu.row))}
          <hr />
          {menu.row.kind !== "Folder" && item(tr("Take snapshot"), () => void api.documentSnapshot({ id: menu.row.id }).then(() => say(tr("Snapshot taken")), fail))}
          {item(menu.row.include_in_export ? tr("Exclude from compile") : tr("Include in compile"), () => void api.documentUpdate({ id: menu.row.id, include_in_export: !menu.row.include_in_export }).catch(fail))}
          <hr />
          {item(tr("Delete"), () => void remove(menu.row), FIXED(menu.row))}
        </div>
      )}
    </>
  );
}
