import { useEditorState, type Editor } from "@tiptap/react";
import { useState } from "react";
import { tr } from "../i18n";
import * as Icon from "../shell/icons";
import css from "./editor.module.css";

const ICON = 15;

/** The formatting buttons of a small rich field (a synopsis, an author's note): marks and a link. */
export function MiniToolbar({ editor }: { editor: Editor }) {
  const [linking, setLinking] = useState(false);
  const [url, setUrl] = useState("");
  const s = useEditorState({
    editor,
    selector: ({ editor: e }) => ({ bold: e.isActive("bold"), italic: e.isActive("italic"), underline: e.isActive("underline"), strike: e.isActive("strike"), link: e.isActive("link"), href: (e.getAttributes("link").href as string | undefined) ?? "" }),
  });
  const tool = (label: string, on: boolean, run: () => void, face: React.ReactNode) => (
    <button type="button" className={css.tool} aria-pressed={on} title={label} aria-label={label} onMouseDown={(e) => e.preventDefault()} onClick={run}>{face}</button>
  );
  const apply = () => {
    const href = /^[a-z][a-z0-9+.-]*:/i.test(url.trim()) ? url.trim() : url.trim() ? `https://${url.trim()}` : "";
    if (href) editor.chain().focus().extendMarkRange("link").setLink({ href }).run();
    else editor.chain().focus().extendMarkRange("link").unsetLink().run();
    setLinking(false);
  };
  return (
    <div className={css.miniBar} role="toolbar" aria-label={tr("Formatting")}>
      {tool(tr("Bold"), s.bold, () => editor.chain().focus().toggleBold().run(), <Icon.FormatBold size={ICON} />)}
      {tool(tr("Italic"), s.italic, () => editor.chain().focus().toggleItalic().run(), <Icon.FormatItalic size={ICON} />)}
      {tool(tr("Underline"), s.underline, () => editor.chain().focus().toggleUnderline().run(), <Icon.FormatUnderline size={ICON} />)}
      {tool(tr("Strikethrough"), s.strike, () => editor.chain().focus().toggleStrike().run(), <Icon.FormatStrike size={ICON} />)}
      {tool(tr("Link"), s.link, () => { setUrl(s.href); setLinking(true); }, <Icon.FormatLink size={ICON} />)}
      {linking && (
        <form onSubmit={(e) => { e.preventDefault(); apply(); }} className={css.linkForm}>
          <input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" aria-label={tr("Web address")} />
          <button type="submit">{tr("Apply")}</button>
          <button type="button" onClick={() => setLinking(false)}>{tr("Cancel")}</button>
        </form>
      )}
    </div>
  );
}
