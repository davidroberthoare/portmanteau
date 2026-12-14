import { Selection } from "@tiptap/pm/state";
import type { Editor } from "@tiptap/react";
import { useCallback, useEffect, useRef, useState, type MutableRefObject } from "react";
import type { StyleSheet } from "../api";
import { tr } from "../i18n";
import css from "./editor.module.css";
import { Dialog } from "../shell/Dialog";
import { cueSuggestions, isCue, NEW_CHARACTER, type Line, type Suggestion } from "./script";
import type { CueKeys } from "./schema";

interface Open {
  items: Suggestion[];
  selected: number;
  x: number;
  y: number;
  paragraph: number;
}

/**
 * The character-name popup of a script (as in the egui editor): it opens while the writer
 * types in a cue, or sits in a fresh empty one, and never because the caret passed over an
 * existing cue. Up/Down/Enter/Escape reach it through `keys` (see the Keys extension).
 */
export function CuePopup({
  editor,
  sheet,
  cast,
  keys,
  addCharacter,
}: {
  editor: Editor;
  sheet: StyleSheet;
  cast: string[];
  keys: MutableRefObject<CueKeys | null>;
  addCharacter: (name: string, notes?: string) => void;
}) {
  const [creating, setCreating] = useState<{ paragraph: number; name: string } | null>(null);
  const [open, setOpen] = useState<Open | null>(null);
  const live = useRef<Open | null>(null);
  const dismissed = useRef(-1);
  live.current = open;

  /** Put `name` in the cue at `paragraph` and move on to the next line (normally dialogue). */
  const commit = useCallback(
    (paragraph: number, name: string) => {
      const { state, view } = editor;
      const para = state.doc.child(paragraph);
      let start = 0;
      for (let i = 0; i < paragraph; i++) start += state.doc.child(i).nodeSize;
      const tr1 = state.tr;
      if (name) tr1.replaceWith(start + 1, start + 1 + para.content.size, state.schema.text(name));
      // Reuse the next paragraph when it already has the wanted style, else add one.
      const wanted = sheet.styles.find((s) => s.id === para.attrs.styleId)?.next_style ?? sheet.default_style;
      const after = start + 1 + (name ? name.length : 0) + 1;
      const doc = tr1.doc;
      const next = paragraph + 1 < doc.childCount ? doc.child(paragraph + 1) : null;
      if (!(next && next.attrs.styleId === wanted)) tr1.insert(after, state.schema.nodes.paragraph.create({ styleId: wanted }));
      tr1.setSelection(Selection.near(tr1.doc.resolve(after + 1)));
      dismissed.current = paragraph;
      setOpen(null);
      view.dispatch(tr1);
      view.focus();
    },
    [editor, sheet],
  );

  const accept = useCallback(
    (index: number) => {
      const o = live.current;
      const pick = o?.items[index];
      if (!o || !pick) return;
      const typed = editor.state.doc.child(o.paragraph).textContent.trim();
      if (pick.insert === NEW_CHARACTER) {
        setOpen(null);
        setCreating({ paragraph: o.paragraph, name: typed });
        return;
      }
      commit(o.paragraph, pick.insert);
    },
    [editor, commit],
  );

  useEffect(() => {
    const refresh = (typed: boolean) => {
      const { state, view } = editor;
      const { selection } = state;
      const { $from } = selection;
      const para = $from.parent;
      const index = $from.index(0);
      if (!selection.empty || para.type.name !== "paragraph" || !isCue(para.attrs.styleId) || $from.parentOffset !== para.content.size) return setOpen(null);
      const text = para.textContent;
      if (!text && !typed) {
        /* a fresh empty cue opens it */
      } else if (!typed && text) return setOpen(null);
      if (dismissed.current === index) return setOpen(null);
      const lines: Line[] = [];
      state.doc.forEach((n) => lines.push({ styleId: n.attrs.styleId as string, text: n.textContent }));
      const items = cueSuggestions(lines, index, text.trim(), cast);
      if (!items.length) return setOpen(null);
      const at = view.coordsAtPos(selection.from);
      setOpen({ items, selected: 0, x: at.left, y: at.bottom + 4, paragraph: index });
    };
    const onTransaction = ({ transaction }: { transaction: { docChanged: boolean } }) => {
      if (transaction.docChanged) dismissed.current = dismissed.current === editor.state.selection.$from.index(0) ? dismissed.current : -1;
      refresh(transaction.docChanged);
    };
    editor.on("transaction", onTransaction);
    const blur = () => setOpen(null);
    editor.on("blur", blur);
    return () => {
      editor.off("transaction", onTransaction);
      editor.off("blur", blur);
    };
  }, [editor, cast]);

  useEffect(() => {
    keys.current = open
      ? {
          move: (by) => setOpen((o) => (o ? { ...o, selected: (o.selected + by + o.items.length) % o.items.length } : o)),
          accept: () => accept(live.current?.selected ?? 0),
          dismiss: () => {
            dismissed.current = live.current?.paragraph ?? -1;
            setOpen(null);
          },
        }
      : null;
  }, [open, keys, accept]);

  const finish = (name: string, notes: string) => {
    const c = creating;
    setCreating(null);
    if (!c) return;
    if (name.trim()) addCharacter(name.trim(), notes.trim());
    commit(c.paragraph, name.trim());
    // The dialog hands focus back to what had it before; take it for the new dialogue line.
    for (const ms of [0, 60, 200]) window.setTimeout(() => editor.view.focus(), ms);
  };
  if (creating) return <NewCharacter initial={creating.name} onDone={finish} onCancel={() => { setCreating(null); editor.commands.focus(); }} />;
  if (!open) return null;
  return (
    <ul className={css.cue} style={{ left: open.x, top: open.y }} role="listbox" aria-label={tr("Character names")}>
      {open.items.map((item, i) => (
        <li key={item.insert} role="option" aria-selected={i === open.selected} className={i === open.selected ? css.cueOn : undefined} onMouseDown={(e) => { e.preventDefault(); accept(i); }}>
          {item.insert === NEW_CHARACTER ? tr("+ New character") : item.label.toUpperCase()}
        </li>
      ))}
    </ul>
  );
}

/** The small "new character" dialog: the name is selected so it can be retyped; Enter in either field finishes. */
function NewCharacter({ initial, onDone, onCancel }: { initial: string; onDone: (name: string, notes: string) => void; onCancel: () => void }) {
  const [name, setName] = useState(initial);
  const [notes, setNotes] = useState("");
  const nameRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const t = setTimeout(() => { nameRef.current?.focus(); nameRef.current?.select(); }, 0);
    return () => clearTimeout(t);
  }, []);
  return (
    <Dialog title={tr("New character")} onClose={onCancel}>
      <form onSubmit={(e) => { e.preventDefault(); onDone(name, notes); }} className={css.linkForm} style={{ flexDirection: "column" }}>
        <input ref={nameRef} value={name} onChange={(e) => setName(e.target.value)} aria-label={tr("Character name")} />
        <input value={notes} onChange={(e) => setNotes(e.target.value)} placeholder={tr("Notes (optional)")} aria-label={tr("Notes")} />
        <button type="submit">{tr("Add character")}</button>
      </form>
    </Dialog>
  );
}
