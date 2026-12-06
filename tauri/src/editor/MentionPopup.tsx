import type { Editor } from "@tiptap/react";
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { tr } from "../i18n";
import css from "./editor.module.css";
import { currentMention, matches, type Target } from "./mention";

interface Open { items: Target[]; selected: number; x: number; y: number; back: number }

/** Everything an `@` can point at: database items, research notes, then manuscript documents. */
async function loadTargets(): Promise<Target[]> {
  const [items, research, rows] = await Promise.all([api.itemList(), api.researchList(), api.documentList()]);
  const notes = new Set(research.map((r) => r.id));
  return [
    ...items.items.filter((i) => i.title.trim()).map((i) => ({ link: `item:${i.id}`, title: i.title.trim(), group: i.kind, tags: i.tags })),
    ...research.filter((r) => r.title.trim()).map((r) => ({ link: `note:${r.id}`, title: r.title.trim(), group: tr("Research"), tags: [] })),
    ...rows.filter((d) => d.kind !== "Folder" && !notes.has(d.id) && d.title.trim()).map((d) => ({ link: `note:${d.id}`, title: d.title.trim(), group: d.kind, tags: [] })),
  ];
}

/**
 * The `@` list under the caret in any rich field. The choice becomes a link (`item:<id>` or
 * `note:<id>`); Ctrl/Cmd+click follows it. Up/Down move, Enter or Tab choose, Escape closes.
 */
export function MentionPopup({ editor }: { editor: Editor }) {
  const [open, setOpen] = useState<Open | null>(null);
  const live = useRef<Open | null>(null);
  const targets = useRef<Target[] | null>(null);
  const dismissedAt = useRef(-1);
  live.current = open;

  const accept = (index: number) => {
    const o = live.current;
    const pick = o?.items[index];
    if (!o || !pick) return;
    const { state, view } = editor;
    const to = state.selection.from;
    const from = to - o.back;
    const mark = state.schema.marks.link.create({ href: pick.link });
    const tr1 = state.tr.replaceWith(from, to, state.schema.text(pick.title, [mark]));
    tr1.removeStoredMark(state.schema.marks.link);
    setOpen(null);
    view.dispatch(tr1);
    view.focus();
  };

  useEffect(() => {
    const refresh = () => {
      const { state, view } = editor;
      const { selection } = state;
      if (!selection.empty || !selection.$from.parent.isTextblock) return setOpen(null);
      const before = selection.$from.parent.textBetween(0, selection.$from.parentOffset, undefined, "￼");
      const found = currentMention(before);
      if (!found) { dismissedAt.current = -1; return setOpen(null); }
      const start = selection.from - found.back;
      if (dismissedAt.current === start) return setOpen(null);
      const show = (all: Target[]) => {
        const items = matches(all, found.query);
        if (!items.length) return setOpen(null);
        const at = view.coordsAtPos(selection.from);
        setOpen((o) => ({ items, selected: o && o.back === found.back ? Math.min(o.selected, items.length - 1) : 0, x: at.left, y: at.bottom + 4, back: found.back }));
      };
      if (targets.current) show(targets.current);
      else void loadTargets().then((all) => { targets.current = all; if (editor.isFocused) refresh(); }, () => {});
    };
    const onTransaction = () => refresh();
    const onFocus = () => { targets.current = null; };
    editor.on("transaction", onTransaction);
    editor.on("focus", onFocus);
    editor.on("blur", () => setOpen(null));
    const keys = (e: KeyboardEvent) => {
      const o = live.current;
      if (!o) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault(); e.stopPropagation();
        const by = e.key === "ArrowDown" ? 1 : -1;
        setOpen({ ...o, selected: (o.selected + by + o.items.length) % o.items.length });
      } else if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault(); e.stopPropagation();
        accept(o.selected);
      } else if (e.key === "Escape") {
        e.preventDefault(); e.stopPropagation();
        dismissedAt.current = editor.state.selection.from - o.back;
        setOpen(null);
      }
    };
    const dom = editor.view.dom;
    dom.addEventListener("keydown", keys, true);
    return () => {
      editor.off("transaction", onTransaction);
      editor.off("focus", onFocus);
      dom.removeEventListener("keydown", keys, true);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editor]);

  if (!open) return null;
  return (
    <ul className={css.cue} style={{ left: open.x, top: open.y }} role="listbox" aria-label={tr("Mention")}>
      {open.items.map((t, i) => (
        <li key={t.link} role="option" aria-selected={i === open.selected} className={i === open.selected ? css.cueOn : undefined} onMouseDown={(e) => { e.preventDefault(); accept(i); }}>
          {t.title} <small style={{ opacity: 0.6 }}>{t.group}</small>
        </li>
      ))}
    </ul>
  );
}
