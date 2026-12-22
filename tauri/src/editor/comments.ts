// Comments live on the document (`comment.*` commands); the text only carries their ids, as marks.
import type { Node as PmNode } from "@tiptap/pm/model";
import { Fragment, Slice } from "@tiptap/pm/model";
import type { Editor } from "@tiptap/react";
import { useCallback, useEffect, useState } from "react";
import { api, onProjectChanged, type CommentRow } from "../api";
import { useUi } from "../state/ui";

/** The comment ids on the text nodes of a range around one position (both sides of it). */
export function commentIdsAt(doc: PmNode, pos: number): string[] {
  const $pos = doc.resolve(pos);
  const marks = [...($pos.nodeAfter?.marks ?? []), ...($pos.nodeBefore?.marks ?? [])];
  return [...new Set(marks.filter((m) => m.type.name === "comment").map((m) => m.attrs.id as string))];
}

/** From the first to the last text carrying comment `id`; null when there is none. */
export function commentRange(doc: PmNode, id: string): { from: number; to: number } | null {
  let from = -1;
  let to = -1;
  doc.descendants((node, pos) => {
    if (!node.isText || !node.marks.some((m) => m.type.name === "comment" && m.attrs.id === id)) return true;
    if (from < 0) from = pos;
    to = pos + node.nodeSize;
    return true;
  });
  return from < 0 ? null : { from, to };
}

/** Puts comment `id` on a range. Kept out of undo, so undo never brings back a deleted comment's mark. */
export function markComment(editor: Editor, from: number, to: number, id: string) {
  const mark = editor.schema.marks.comment.create({ id });
  editor.view.dispatch(editor.state.tr.addMark(from, to, mark).setMeta("addToHistory", false));
}

/** Takes one comment off the text, leaving any others on it. */
export function unmarkComment(editor: Editor, id: string) {
  const mark = editor.schema.marks.comment.create({ id });
  editor.view.dispatch(editor.state.tr.removeMark(0, editor.state.doc.content.size, mark).setMeta("addToHistory", false));
}

/** Pasted text keeps only the comments that belong to this document. */
export function dropForeignComments(slice: Slice, known: Set<string>): Slice {
  const clean = (fragment: Fragment): Fragment => {
    const out: PmNode[] = [];
    fragment.forEach((node) => {
      const marks = node.marks.filter((m) => m.type.name !== "comment" || known.has(m.attrs.id as string));
      out.push(node.isText ? node.mark(marks) : node.copy(clean(node.content)).mark(marks));
    });
    return Fragment.fromArray(out);
  };
  return new Slice(clean(slice.content), slice.openStart, slice.openEnd);
}

/** Starts a comment on the selection, or on the word at the caret. Nothing is stored until it is saved. */
export function addComment(editor: Editor, docId: string): boolean {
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
  const ui = useUi.getState();
  ui.setCommentDraft({ docId, from, to });
  ui.setChecksOpen(false);
  ui.setCommentsOpen(true);
  return true;
}

/** The document's comments, kept current with every change to the project. */
export function useComments(docId: string) {
  const [comments, setComments] = useState<CommentRow[]>([]);
  const reload = useCallback(() => api.commentList({ id: docId }).then(setComments, () => {}), [docId]);
  useEffect(() => {
    void reload();
    const stop = onProjectChanged(() => void reload());
    return () => void stop.then((f) => f());
  }, [reload]);
  return { comments, reload };
}
