import { NodeSelection } from "@tiptap/pm/state";
import { useEditorState, type Editor } from "@tiptap/react";
import { useEffect, useState } from "react";
import { api } from "../api";
import { tr, trf } from "../i18n";
import css from "./editor.module.css";

export const PICTURE_WIDTHS: [string, number][] = [
  ["Small", 144],
  ["Medium", 324],
  ["Large", 432],
  ["Full width", 468],
];

interface Picked {
  kind: "image" | "note" | null;
  attrs: Record<string, unknown>;
  key: string;
}

/** The note's text as the editor shows it: one line per paragraph. */
export function noteText(content: unknown): string {
  const paras = (content as { paragraphs?: { content: { type: string; text?: string }[] }[] } | undefined)?.paragraphs ?? [];
  return paras.map((p) => p.content.map((c) => (c.type === "text" ? c.text : "")).join("")).join("\n");
}

/** The note a writer typed: paragraphs of the body style, like the `note.update` command. */
export function noteContent(text: string) {
  return { paragraphs: text.split("\n").map((line) => ({ style_id: "body", content: line ? [{ type: "text" as const, text: line, marks: [] }] : [] })) };
}

/** Whether notes print at the foot of the page (footnotes) or at the end of the chapter (endnotes), as the Compile page says. */
function useNotesAtFoot(active: boolean) {
  const [foot, setFoot] = useState(false);
  useEffect(() => {
    if (active) void api.exportSettings("PDF").then((s) => setFoot(s.notes_at === "foot"), () => {});
  }, [active]);
  return foot;
}

/**
 * Shown while a picture or a note is selected: the picture's size, side, wrapping, caption and
 * description (what `document.picture` offers), or the note's text. Changes apply on leaving a field.
 */
export function ObjectBar({ editor }: { editor: Editor }) {
  const picked = useEditorState({
    editor,
    selector: ({ editor: e }): Picked => {
      const sel = e.state.selection;
      if (sel instanceof NodeSelection && (sel.node.type.name === "image" || sel.node.type.name === "note")) {
        return { kind: sel.node.type.name as "image" | "note", attrs: sel.node.attrs, key: `${sel.from}` };
      }
      return { kind: null, attrs: {}, key: "" };
    },
    equalityFn: (a, b) => !!a && !!b && a.kind === b.kind && a.attrs === b.attrs,
  });
  const foot = useNotesAtFoot(picked.kind === "note");
  if (picked.kind === "note") {
    let number = 1;
    editor.state.doc.descendants((node, pos) => {
      if (node.type.name === "note" && pos < Number(picked.key)) number++;
      return true;
    });
    const name = foot ? tr("Footnote") : tr("Endnote");
    return (
      <div className={css.noteBar} role="group" aria-label={name}>
        <div className={css.noteHead}>
          <strong>{trf("{name} {n}", { name, n: number })}</strong>
          <span className={css.hint}>{foot ? tr("Printed at the foot of the page") : tr("Printed at the end of the chapter")}</span>
          <button type="button" onClick={() => editor.chain().focus().deleteSelection().run()}>{trf("Remove {name}", { name: name.toLowerCase() })}</button>
        </div>
        <textarea
          key={picked.key}
          autoFocus
          rows={3}
          aria-label={name}
          defaultValue={noteText(picked.attrs.content)}
          onBlur={(e) => editor.chain().updateAttributes("note", { content: noteContent(e.target.value) }).run()}
        />
      </div>
    );
  }
  if (picked.kind !== "image") return null;
  const a = picked.attrs as { width: number | null; height: number | null; align: string; wrap: boolean; altText: string; caption: string; padding: number | null };
  // Keeps the picture selected (a plain attribute update drops the selection, and the bar with it).
  const set = (attrs: Record<string, unknown>) =>
    editor.chain().command(({ tr: step, state }) => {
      const pos = Number(picked.key);
      const node = state.doc.nodeAt(pos);
      if (node?.type.name !== "image") return false;
      const selected = state.selection instanceof NodeSelection && state.selection.from === pos;
      step.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs });
      if (selected) step.setSelection(NodeSelection.create(step.doc, pos));
      return true;
    }).run();
  const resize = (width: number) => set({ width, height: a.width && a.height ? (width * a.height) / a.width : null });
  return (
    <div className={css.bar} role="group" aria-label={tr("Picture")}>
      <label>
        {tr("Size")}
        <select value={PICTURE_WIDTHS.some((w) => w[1] === Math.round(a.width ?? 0)) ? Math.round(a.width ?? 0) : ""} onChange={(e) => resize(Number(e.target.value))}>
          {!PICTURE_WIDTHS.some((w) => w[1] === Math.round(a.width ?? 0)) && <option value="">{tr("Custom")}</option>}
          {PICTURE_WIDTHS.map(([name, w]) => (
            <option key={w} value={w}>{tr(name)}</option>
          ))}
        </select>
        <input
          type="number"
          min={8}
          max={1200}
          step={6}
          key={`w${picked.key}${a.width}`}
          defaultValue={Math.round(a.width ?? 0)}
          aria-label={tr("Width in points")}
          title={tr("Width in points; the height follows")}
          style={{ width: 70 }}
          onBlur={(e) => { const w = Number(e.target.value); if (w >= 8 && Math.round(w) !== Math.round(a.width ?? 0)) resize(Math.min(1200, w)); }}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
        />
      </label>
      <label>
        {tr("Side")}
        <select value={a.align} onChange={(e) => set({ align: e.target.value })}>
          <option value="left">{tr("Left")}</option>
          <option value="center">{tr("Centre")}</option>
          <option value="right">{tr("Right")}</option>
        </select>
      </label>
      <label>
        <input type="checkbox" checked={a.wrap} disabled={a.align === "center"} onChange={(e) => set({ wrap: e.target.checked })} />
        {tr("Text wraps around it")}
      </label>
      <label>
        {tr("Space around it")}
        <input type="number" min={0} max={72} step={2} key={`p${picked.key}`} defaultValue={a.padding ?? 10} aria-label={tr("Space around it")} onBlur={(e) => set({ padding: Math.max(0, Math.min(72, Number(e.target.value) || 0)) })} />
      </label>
      <input type="text" key={`c${picked.key}`} defaultValue={a.caption} placeholder={tr("Caption")} aria-label={tr("Caption")} onBlur={(e) => set({ caption: e.target.value })} />
      <input type="text" key={`a${picked.key}`} defaultValue={a.altText} placeholder={tr("Description")} aria-label={tr("Description")} onBlur={(e) => set({ altText: e.target.value })} />
      <button type="button" onClick={() => editor.chain().focus().deleteSelection().run()}>{tr("Remove picture")}</button>
    </div>
  );
}
