import { Selection } from "@tiptap/pm/state";
import type { Editor } from "@tiptap/react";
import type { RichDocument } from "../api";
import { fromTipTap, toTipTap, type PmDoc } from "./convert";

/**
 * Shows `content` in the editor after a change made elsewhere, without disturbing the writer: nothing
 * happens when the editor already shows it, and the selection (a caret, a range or a picked picture)
 * stays where it was. Returns true when the text was replaced.
 */
export function replaceContent(editor: Editor, content: RichDocument): boolean {
  if (JSON.stringify(content) === JSON.stringify(fromTipTap(editor.getJSON() as PmDoc))) return false;
  const saved = editor.state.selection.toJSON();
  editor.commands.setContent(toTipTap(content), { emitUpdate: false });
  const { state, view } = editor;
  let selection: Selection;
  try {
    selection = Selection.fromJSON(state.doc, saved);
  } catch {
    const at = Math.max(1, Math.min(saved.anchor ?? saved.from ?? 1, state.doc.content.size - 1));
    selection = Selection.near(state.doc.resolve(at));
  }
  view.dispatch(state.tr.setSelection(selection).setMeta("addToHistory", false));
  return true;
}
