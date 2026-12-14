import { EditorContent, useEditor } from "@tiptap/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { RichDocument } from "../api";
import { useProject } from "../state/project";
import { fromTipTap, toTipTap, type PmDoc } from "./convert";
import css from "./editor.module.css";
import { extensions } from "./schema";
import { CheckPopover, type Popup } from "./CheckPopover";
import { checksKey, issueAt } from "./checks";
import { useChecks } from "./useChecks";
import { useSettings } from "../state/settings";
import { MentionPopup } from "./MentionPopup";
import { MiniToolbar } from "./MiniToolbar";
import { useAutosave } from "./useAutosave";
import { replaceContent } from "./sync";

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
  const [popup, setPopup] = useState<Popup | null>(null);
  const [generation, setGeneration] = useState(0);
  const [language, setLanguage] = useState("");
  const spelling = useSettings((st) => st.settings?.spellcheck !== false);
  useEffect(() => void api.spellLanguage().then((r) => setLanguage(r.language), () => {}), []);
  const editor = useEditor({
    extensions: exts,
    content: toTipTap(value),
    editorProps: {
      handleClick: (view, pos) => {
        const issue = issueAt(checksKey.getState(view.state) ?? [], pos);
        if (issue) {
          const at = view.coordsAtPos(issue.from);
          setPopup({ issue, x: at.left, y: at.bottom + 4 });
        } else setPopup(null);
        return false;
      },
      attributes: { spellcheck: "false", "aria-label": label, role: "textbox", "aria-multiline": "true", "data-placeholder": placeholder },
    },
    onUpdate: ({ editor: e }) => autosave.change((() => { const d = e.state.doc; return () => fromTipTap(d.toJSON() as PmDoc); })()),
    onBlur: () => void autosave.flush(),
  });
  useChecks(editor, { docId: label, text: () => (editor ? editor.state.doc.children.map((n) => n.textContent).join("\n") : ""), flush: autosave.flush, grammar: false, spelling, language, generation });
  useEffect(() => {
    const stop = onProjectChanged(({ revision }) => {
      if (!useProject.getState().sawEvent(revision) || autosave.pending() || !editor) return;
      void load().then((fresh) => {
        const text = JSON.stringify(fresh);
        if (text === lastSaved.current || autosave.pending()) return;
        lastSaved.current = text;
        replaceContent(editor, fresh);
      }, () => {});
    });
    return () => void stop.then((f) => f());
  }, [editor, load, autosave]);
  return (
    <>
      {editor && <MiniToolbar editor={editor} />}
      <EditorContent editor={editor} className={`pm-editor ${css.field}`} />
      {editor && <MentionPopup editor={editor} />}
      {editor && popup && <CheckPopover editor={editor} popup={popup} onClose={() => setPopup(null)} onDictionaryChanged={() => setGeneration((g) => g + 1)} />}
    </>
  );
}
