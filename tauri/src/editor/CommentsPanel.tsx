import { useEditorState, type Editor } from "@tiptap/react";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./editor.module.css";

export interface Found { from: number; to: number; text: string; quote: string }

/** Every comment of the open document, in reading order: where it sits, the text it is on, what it says. */
export function findComments(editor: { state: { doc: Editor["state"]["doc"] } }): Found[] {
  const out: Found[] = [];
  editor.state.doc.descendants((node, pos) => {
    if (!node.isText) return true;
    const mark = node.marks.find((m) => m.type.name === "comment");
    if (!mark) return true;
    const last = out[out.length - 1];
    const text = (mark.attrs.text as string) ?? "";
    if (last && last.to === pos && last.text === text) {
      last.to = pos + node.nodeSize;
      last.quote += node.text ?? "";
    } else out.push({ from: pos, to: pos + node.nodeSize, text, quote: node.text ?? "" });
    return true;
  });
  return out;
}

let counted: { doc: unknown; n: number } | null = null;
/** How many comments the document holds; walks the text only when it changed since the last call (this runs on every keystroke). */
export function countComments(editor: Editor): number {
  const doc = editor.state.doc;
  if (counted?.doc === doc) return counted.n;
  let n = 0;
  doc.descendants((node) => {
    if (node.isText && node.marks.some((m) => m.type.name === "comment")) n++;
    return true;
  });
  counted = { doc, n };
  return n;
}

/** The comment at the caret (or the word there, when nothing is selected): puts a new, empty comment on it. */
export function addComment(editor: Editor) {
  let { from, to } = editor.state.selection;
  if (from === to) {
    const $pos = editor.state.doc.resolve(from);
    const text = $pos.parent.textContent;
    let a = $pos.parentOffset;
    let b = a;
    while (a > 0 && /\S/.test(text[a - 1])) a--;
    while (b < text.length && /\S/.test(text[b])) b++;
    if (a === b) return false;
    from = $pos.start() + a;
    to = $pos.start() + b;
  }
  editor.chain().focus().setTextSelection({ from, to }).setMark("comment", { text: "" }).run();
  useUi.getState().setCommentsOpen(true);
  return true;
}

/** The side panel of comments: edit what each says, jump to it, or remove it (the text stays). */
export function CommentsPanel({ editor }: { editor: Editor }) {
  const close = useUi((s) => s.setCommentsOpen);
  const state = useEditorState({
    editor,
    selector: ({ editor: e }) => ({ found: findComments(e), at: e.state.selection.from }),
    equalityFn: (a, b) => !!b && a.at === b.at && JSON.stringify(a.found) === JSON.stringify(b.found),
  });
  const setText = (c: Found, text: string) => {
    const type = editor.schema.marks.comment;
    const tr1 = editor.state.tr.removeMark(c.from, c.to, type).addMark(c.from, c.to, type.create({ text }));
    editor.view.dispatch(tr1);
  };
  const remove = (c: Found) => editor.view.dispatch(editor.state.tr.removeMark(c.from, c.to, editor.schema.marks.comment));
  const go = (c: Found) => editor.chain().focus().setTextSelection({ from: c.from, to: c.to }).scrollIntoView().run();
  return (
    <aside className={css.checksPanel} aria-label={tr("Comments")}>
      <div className={css.checksHead}>
        <strong>{tr("Comments")}</strong>
        <button type="button" className={css.tool} aria-label={tr("Close")} title={tr("Close")} onClick={() => close(false)}>×</button>
      </div>
      <p className={css.hint} style={{ margin: 0 }}>{tr("Notes to yourself on the text. They are never printed.")}</p>
      {state.found.length === 0 && <p className={css.hint}>{tr("No comments yet. Select some text and choose Comment.")}</p>}
      <ul className={css.commentList}>
        {state.found.map((c) => {
          const here = state.at >= c.from && state.at <= c.to;
          return (
            <li key={c.from} data-from={c.from} data-current={here || undefined}>
              <button type="button" className={css.commentQuote} onClick={() => go(c)} title={tr("Show in the text")}>“{c.quote.length > 60 ? `${c.quote.slice(0, 60)}…` : c.quote}”</button>
              <textarea
                rows={3}
                value={c.text}
                autoFocus={c.text === ""}
                placeholder={tr("Write a comment…")}
                aria-label={trf("Comment on “{text}”", { text: c.quote.slice(0, 30) })}
                onChange={(e) => setText(c, e.target.value)}
              />
              <button type="button" className={css.linkButton} onClick={() => remove(c)}>{tr("Remove comment")}</button>
            </li>
          );
        })}
      </ul>
    </aside>
  );
}
