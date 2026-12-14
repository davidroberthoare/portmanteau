import { Selection } from "@tiptap/pm/state";
import type { Editor } from "@tiptap/react";
import type { RichDocument } from "../api";
import { fromTipTap, toTipTap, type PmDoc } from "./convert";

/**
 * Shows `content` in the editor after a change made elsewhere, without disturbing the writer: nothing
 * happens when the editor already shows it, and the selection (a caret, a range or a picked picture)
 * stays where it was. Returns true when the text was replaced.
 */
/**
 * The document as text with its keys in a fixed order. The editor and the backend list the same
 * fields in different orders, so plain JSON.stringify calls identical content different.
 */
export function stable(value: unknown): string {
  return JSON.stringify(value, (_k, v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) : v));
}

export function replaceContent(editor: Editor, content: RichDocument): boolean {
  if (stable(content) === stable(fromTipTap(editor.getJSON() as PmDoc))) return false;
  // Review aid: the e2e tests read how often a field was replaced from outside.
  (window as unknown as { __reloads?: number }).__reloads = ((window as unknown as { __reloads?: number }).__reloads ?? 0) + 1;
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
