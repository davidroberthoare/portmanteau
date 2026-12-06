import { EditorContent, useEditor } from "@tiptap/react";
import { useEffect, useMemo, useRef } from "react";
import { onProjectChanged } from "../api";
import type { RichDocument } from "../api";
import { useProject } from "../state/project";
import { fromTipTap, toTipTap, type PmDoc } from "./convert";
import css from "./editor.module.css";
import { extensions } from "./schema";
import { MentionPopup } from "./MentionPopup";
import { useAutosave } from "./useAutosave";

/**
 * A small rich-text field (a document's synopsis or notes): the same schema and converters as
 * the main editor, saved 600 ms after typing stops and when it loses focus. `load` reads the
 * current value so changes made elsewhere show up; `save` writes it.
 */
export function RichField({ label, placeholder, value, load, save }: {
  label: string;
  placeholder: string;
  value: RichDocument;
  load: () => Promise<RichDocument>;
  save: (content: RichDocument) => Promise<void>;
}) {
  const lastSaved = useRef(JSON.stringify(value));
  const autosave = useAutosave<RichDocument>(async (content) => {
    const text = JSON.stringify(content);
    if (text === lastSaved.current) return;
    await save(content);
    lastSaved.current = text;
  });
  const exts = useMemo(() => extensions({ defaultStyle: "body", nextStyle: () => undefined }), []);
  const editor = useEditor({
    extensions: exts,
    content: toTipTap(value),
    editorProps: { attributes: { spellcheck: "false", "aria-label": label, role: "textbox", "aria-multiline": "true", "data-placeholder": placeholder } },
    onUpdate: ({ editor: e }) => autosave.change(fromTipTap(e.getJSON() as PmDoc)),
    onBlur: () => void autosave.flush(),
  });
  useEffect(() => {
    const stop = onProjectChanged(({ revision }) => {
      if (!useProject.getState().sawEvent(revision) || autosave.pending() || !editor) return;
      void load().then((fresh) => {
        const text = JSON.stringify(fresh);
        if (text === lastSaved.current || autosave.pending()) return;
        lastSaved.current = text;
        editor.commands.setContent(toTipTap(fresh), { emitUpdate: false });
      }, () => {});
    });
    return () => void stop.then((f) => f());
  }, [editor, load, autosave]);
  return (
    <>
      <EditorContent editor={editor} className={`pm-editor ${css.field}`} />
      {editor && <MentionPopup editor={editor} />}
    </>
  );
}
