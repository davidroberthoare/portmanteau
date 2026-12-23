import * as Icon from "./icons";
import { useEffect, useMemo, useRef, useState } from "react";
import { buildTree, flatten } from "../binder/tree";
import { matterRoot, specialPages } from "../binder/special";
import { dragGhost } from "../binder/ghost";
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
  // Ctrl/Cmd+click adds or removes a row, Shift+click takes everything from the last click; `picked` holds the whole group.
  const [picked, setPicked] = useState<string[]>([]);
  const [sub, setSub] = useState(false);
  const anchor = useRef<string | null>(null);
  const group = (row: DocumentRow): DocumentRow[] => {
    if (picked.length < 2 || !picked.includes(row.id)) return [row];
    const chosen = new Set(picked);
    // A folder carries what is inside it, so a row whose folder is also picked is not counted twice.
    const inside = (r: DocumentRow) => { for (let p = r.parent; p; p = rows.find((x) => x.id === p)?.parent ?? null) if (chosen.has(p)) return true; return false; };
    return visible.map((v) => v.node.row).filter((r) => chosen.has(r.id) && !FIXED(r) && !inside(r));
  };
  const click = (e: React.MouseEvent, row: DocumentRow) => {
    if (e.ctrlKey || e.metaKey) {
      const base = picked.length ? picked : selectedId ? [selectedId] : [];
      const next = base.includes(row.id) ? base.filter((x) => x !== row.id) : [...base, row.id];
      setPicked(next);
      anchor.current = row.id;
      if (!base.includes(row.id)) select(row.id);
    } else if (e.shiftKey && (anchor.current ?? selectedId)) {
      const from = visible.findIndex((v) => v.node.row.id === (anchor.current ?? selectedId));
      const to = visible.findIndex((v) => v.node.row.id === row.id);
      if (from < 0 || to < 0) return select(row.id);
      const [a, b] = from < to ? [from, to] : [to, from];
      setPicked(visible.slice(a, b + 1).map((v) => v.node.row.id));
      select(row.id);
    } else {
      setPicked([]);
      anchor.current = row.id;
      select(row.id);
    }
  };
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

  /** New things go into the selected folder, else next to the selected document, else the top of the Contents folder. */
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

  const removeMany = async (list: DocumentRow[]) => {
    if (list.length === 1) return remove(list[0]);
    const ok = await confirm(trf("Delete these {n} items and everything inside them?", { n: list.length }), tr("Delete"), tr("Cancel"), tr("Delete"));
    if (!ok) return;
    try {
      const removed: unknown[] = [];
      for (const r of list) removed.push(...(await api.documentDelete({ id: r.id })).removed);
      if (list.some((r) => r.id === selectedId)) select(null);
      setPicked([]);
      say(trf("Deleted {n} items", { n: list.length }), false, { label: tr("Undo"), run: () => void api.documentRestore({ documents: removed }).catch(fail) });
    } catch (e) {
      fail(e as Error);
    }
  };

  const drop = async (target: DocumentRow, zone: Zone) => {
    const moving = drag ? group(rows.find((r) => r.id === drag) ?? target).map((r) => r.id) : [];
    const first = drag ? movePayload(rows, drag, target.id, zone) : null;
    setDrag(null);
    setOver(null);
    if (!first || !moving.length) return;
    try {
      // The first row lands where it was dropped; the others follow it, in binder order.
      const where = { ...first } as Record<string, unknown>;
      delete where.id;
      for (const id of moving.includes(drag!) ? moving : [drag!]) {
        const payload = movePayload(rows, id, target.id, zone) ? { id, ...where } : null;
        if (payload) await api.documentMove(payload as Parameters<typeof api.documentMove>[0]);
      }
    } catch (e) {
      fail(e as Error);
    }
  };

  const addSpecial = (root: { id: string; front: boolean }, page: { title: string; text: string }) =>
    void api.documentCreate({ parent: root.id, title: page.title, kind: root.front ? "FrontMatter" : "BackMatter", medium: "Prose" })
      .then(({ id }) => api.documentUpdate({ id, text: page.text }).then(() => id))
      .then((id) => {
        useUi.setState((st) => ({ collapsed: new Set([...st.collapsed].filter((c) => c !== root.id)) }));
        select(id);
      }, fail);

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
              aria-selected={selectedId === row.id || picked.includes(row.id)}
              className={`${css.row} ${hint} ${row.include_in_export ? "" : css.excluded}`}
              style={{ paddingLeft: 8 + depth * 16 }}
              draggable={!FIXED(row)}
              onDragStart={(e) => { setDrag(row.id); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", row.id); dragGhost(e); }}
              onDragEnd={() => { setDrag(null); setOver(null); }}
              onDragOver={(e) => {
                if (!drag) return;
                const box = e.currentTarget.getBoundingClientRect();
                const zone = zoneFor(e.clientY - box.top, box.height, isFolder);
                if (!movePayload(rows, drag, row.id, zone)) return setOver(null);
                e.preventDefault();
                setOver({ id: row.id, zone });
              }}
              onDrop={(e) => { e.preventDefault(); if (over?.id === row.id) void drop(row, over.zone); }}
              onClick={(e) => click(e, row)}
              onDoubleClick={() => setView("write")}
              onContextMenu={(e) => { e.preventDefault(); if (!picked.includes(row.id)) { setPicked([]); select(row.id); } setSub(false); setMenu({ row, x: e.clientX, y: e.clientY }); }}
            >
              {isFolder ? (
                <span onClick={(e) => { e.stopPropagation(); toggleCollapsed(row.id); }} aria-label={collapsed.has(row.id) ? tr("Expand") : tr("Collapse")}>
                  {collapsed.has(row.id) ? <Icon.ChevronRight size={14} /> : <Icon.ChevronDown size={14} />}
                </span>
              ) : null}
              {isFolder ? <Icon.Folder size={16} className={css.folderIcon} /> : <Icon.Document size={16} className={css.rowWords} />}
              <span className={css.rowTitle}>{row.title || tr("Untitled")}</span>
              {!row.include_in_export && <span className={css.rowWords}>{tr("(excluded)")}</span>}
              {row.open_comments > 0 && <span className={css.commentCount} title={trf("{count} open comments", { count: row.open_comments })}>{row.open_comments}</span>}
              {!isFolder && <span className={css.rowWords}>{row.words}</span>}
            </button>
          );
        })}
      </div>
      <p className={css.binderKind}>{tr("Collections")}</p>
      <button type="button" className={css.row} onClick={() => setView("corkboard")}><Icon.Corkboard size={16} className={css.rowWords} /><span className={css.rowTitle}>{tr("Corkboard")}</span></button>
      <button type="button" className={css.row} onClick={() => setView("research")}><Icon.Research size={16} className={css.rowWords} /><span className={css.rowTitle}>{tr("Research notes")}</span></button>
      {menu && (() => {
        const many = group(menu.row);
        const root = many.length === 1 ? matterRoot(rows, menu.row.id) : null;
        const allIncluded = many.every((r) => r.include_in_export);
        if (many.length > 1) {
          return (
            <div className={css.contextMenu} role="menu" style={{ left: menu.x, top: menu.y }} onClick={(e) => e.stopPropagation()}>
              <span className={css.rowWords} style={{ padding: "4px 10px" }}>{trf("{n} items selected", { n: many.length })}</span>
              {item(allIncluded ? tr("Exclude from compile") : tr("Include in compile"), () => void Promise.all(many.map((r) => api.documentUpdate({ id: r.id, include_in_export: !allIncluded }))).catch(fail))}
              <hr />
              {item(tr("Delete"), () => void removeMany(many))}
            </div>
          );
        }
        return (
          <div className={css.contextMenu} role="menu" style={{ left: menu.x, top: menu.y }} onClick={(e) => e.stopPropagation()}>
            {menu.row.kind !== "Folder" && item(tr("Open"), () => setView("write"))}
            {item(tr("New document"), () => create(false, menu.row))}
            {item(tr("New folder"), () => create(true, menu.row))}
            {root && (
              <button type="button" role="menuitem" aria-haspopup="menu" aria-expanded={sub} onClick={() => setSub(true)} onMouseEnter={() => setSub(true)}>{tr("New special")} ▸</button>
            )}
            <hr />
            {item(tr("Move up"), () => void api.documentMove({ id: menu.row.id, direction: "up" }).catch(fail), FIXED(menu.row))}
            {item(tr("Move down"), () => void api.documentMove({ id: menu.row.id, direction: "down" }).catch(fail), FIXED(menu.row))}
            <hr />
            {menu.row.kind !== "Folder" && item(tr("Take snapshot"), () => void api.documentSnapshot({ id: menu.row.id }).then(() => say(tr("Snapshot taken")), fail))}
            {item(menu.row.include_in_export ? tr("Exclude from compile") : tr("Include in compile"), () => void api.documentUpdate({ id: menu.row.id, include_in_export: !menu.row.include_in_export }).catch(fail))}
            <hr />
            {item(tr("Delete"), () => void remove(menu.row), FIXED(menu.row))}
            {root && sub && (
              <div className={css.contextMenu} role="menu" aria-label={tr("New special")} style={{ position: "absolute", left: "100%", top: 0, maxHeight: 360, overflow: "auto" }} onClick={(e) => e.stopPropagation()}>
                {specialPages().filter((p) => p.front === root.front).map((p) => item(p.title, () => addSpecial(root, p)))}
              </div>
            )}
          </div>
        );
      })()}
    </>
  );
}
