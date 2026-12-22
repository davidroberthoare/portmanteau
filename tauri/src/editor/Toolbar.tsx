import { useEditorState, type Editor } from "@tiptap/react";
import { useEffect, useState, type ReactNode } from "react";
import type { StyleSheet } from "../api";
import { tr } from "../i18n";
import { openWebAddress } from "../api/dialogs";
import { Dialog } from "../shell/Dialog";
import css from "./editor.module.css";
import { useUi } from "../state/ui";
import { filesAvailable } from "../api/dialogs";
import { InsertImage } from "./InsertImage";
import { DUAL_CHARACTER } from "./script";
import * as Icon from "../shell/icons";
import { checksKey } from "./checks";

/** Only web addresses are linked; a bare "example.com" gets https://. */
export function normaliseUrl(input: string): string | null {
  const text = input.trim();
  if (!text) return null;
  const withScheme = /^[a-z][a-z0-9+.-]*:/i.test(text) ? text : `https://${text}`;
  return /^https?:\/\/[^\s]+$/i.test(withScheme) ? withScheme : null;
}

const ICON = 18;

export function Toolbar({ editor, sheet, notes, openComments, onComment }: {
  editor: Editor;
  sheet: StyleSheet;
  notes: boolean;
  /** Comments not yet resolved. */
  openComments: number;
  /** Starts a comment on the selection; left out where comments are not offered (the second editor). */
  onComment?: () => void;
}) {
  const checksOpen = useUi((st) => st.checksOpen);
  const commentsOpen = useUi((st) => st.commentsOpen);
  const setCommentsOpen = useUi((st) => st.setCommentsOpen);
  const setChecksOpen = useUi((st) => st.setChecksOpen);
  const [imageOpen, setImageOpen] = useState(false);
  const insertNote = () => {
    editor.chain().focus().insertContent({ type: "note", attrs: { content: { paragraphs: [] } } }).run();
    editor.commands.setNodeSelection(editor.state.selection.from - 1);
  };
  // The Insert menu (and Ctrl/Cmd+Alt+F) reach the open editor through this event.
  useEffect(() => {
    const on = (e: Event) => {
      const what = (e as CustomEvent<string>).detail;
      if (what === "image") setImageOpen(true);
      else if (what === "note" && notes) insertNote();
    };
    window.addEventListener("pm-insert", on);
    return () => window.removeEventListener("pm-insert", on);
  });
  const [linkOpen, setLinkOpen] = useState(false);
  const [url, setUrl] = useState("");
  const s = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      bold: e.isActive("bold"),
      italic: e.isActive("italic"),
      underline: e.isActive("underline"),
      strike: e.isActive("strike"),
      highlight: e.isActive("highlight"),
      link: e.isActive("link"),
      style: (e.getAttributes("paragraph").styleId as string | undefined) ?? sheet.default_style,
      problems: (checksKey.getState(e.state) ?? []).length,
      canUndo: e.can().undo(),
      canRedo: e.can().redo(),
    }),
  });
  const toggle = (label: string, active: boolean, run: () => void, face: ReactNode) => (
    <button type="button" className={css.tool} aria-pressed={active} title={label} aria-label={label} onMouseDown={(e) => e.preventDefault()} onClick={run}>
      {face}
    </button>
  );
  const hasLink = Boolean(editor.getAttributes("link").href);
  const openLink = () => {
    setUrl((editor.getAttributes("link").href as string | undefined) ?? "");
    setLinkOpen(true);
  };
  useEffect(() => {
    const dom = editor.view.dom;
    const comment = () => onComment?.();
    dom.addEventListener("pm-comment", comment);
    dom.addEventListener("pm-link", openLink);
    return () => { dom.removeEventListener("pm-link", openLink); dom.removeEventListener("pm-comment", comment); };
  });
  const applyLink = () => {
    const href = normaliseUrl(url);
    if (href) editor.chain().focus().extendMarkRange("link").setLink({ href }).run();
    else if (!url.trim()) editor.chain().focus().extendMarkRange("link").unsetLink().run();
    setLinkOpen(false);
  };
  return (
    <div className={css.toolbar} role="toolbar" aria-label={tr("Formatting")}>
      <select
        className={css.styleSelect}
        aria-label={tr("Paragraph style")}
        value={s.style}
        onChange={(e) => editor.chain().focus().updateAttributes("paragraph", { styleId: e.target.value }).run()}
      >
        {sheet.styles.map((st) => (
          <option key={st.id} value={st.id}>{st.name}</option>
        ))}
      </select>
      {toggle(tr("Bold"), s.bold, () => editor.chain().focus().toggleBold().run(), <Icon.FormatBold size={ICON} />)}
      {toggle(tr("Italic"), s.italic, () => editor.chain().focus().toggleItalic().run(), <Icon.FormatItalic size={ICON} />)}
      {toggle(tr("Underline"), s.underline, () => editor.chain().focus().toggleUnderline().run(), <Icon.FormatUnderline size={ICON} />)}
      {toggle(tr("Strikethrough"), s.strike, () => editor.chain().focus().toggleStrike().run(), <Icon.FormatStrike size={ICON} />)}
      {toggle(tr("Highlight (Ctrl/Cmd+Shift+H)"), s.highlight, () => editor.chain().focus().toggleMark("highlight").run(), <Icon.FormatHighlight size={ICON} />)}
      {sheet.styles.some((st) => st.id === DUAL_CHARACTER) && (
        <button
          type="button"
          className={css.tool}
          aria-pressed={s.style === DUAL_CHARACTER}
          disabled={s.style !== "character" && s.style !== DUAL_CHARACTER}
          aria-label={tr("Dual dialogue")}
          title={tr("Dual dialogue: this speaker talks at the same time as the one above, side by side on the page")}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => editor.chain().focus().updateAttributes("paragraph", { styleId: s.style === DUAL_CHARACTER ? "character" : DUAL_CHARACTER }).run()}
        >
          <Icon.FormatParallel size={ICON} />
        </button>
      )}
      {onComment && toggle(tr("Add comment (Ctrl/Cmd+Alt+M)"), false, onComment, <Icon.FormatComment size={ICON} />)}
      {toggle(tr("Link"), s.link, openLink, <Icon.FormatLink size={ICON} />)}
      {filesAvailable() && (
        <button type="button" className={css.tool} title={tr("Insert image…")} aria-label={tr("Insert image…")} onMouseDown={(e) => e.preventDefault()} onClick={() => setImageOpen(true)}>
          <Icon.FormatImage size={ICON} />
        </button>
      )}
      {notes && (
        <button
          type="button"
          className={css.tool}
          title={tr("Insert note")}
          aria-label={tr("Insert note")}
          onMouseDown={(e) => e.preventDefault()}
          onClick={insertNote}
        >
          <Icon.FormatNote size={ICON} />
        </button>
      )}
      <span className={css.gap} />
      <button type="button" className={css.checksButton} aria-pressed={commentsOpen} title={tr("Comments on the text (Ctrl/Cmd+Alt+M adds one)")} onMouseDown={(e) => e.preventDefault()} onClick={() => setCommentsOpen(!commentsOpen)}>
        {tr("Comments")}
        {openComments > 0 && <span className={css.badge}>{openComments}</span>}
      </button>
      <button type="button" className={css.checksButton} aria-pressed={checksOpen} onMouseDown={(e) => e.preventDefault()} onClick={() => setChecksOpen(!checksOpen)}>
        {tr("Proofing")}
        {s.problems > 0 && <span className={css.badge}>{s.problems}</span>}
      </button>
      <span style={{ display: "inline-flex", gap: 2, flex: "none" }}>
      <button type="button" className={css.tool} disabled={!s.canUndo} title={tr("Undo")} aria-label={tr("Undo")} onMouseDown={(e) => e.preventDefault()} onClick={() => editor.chain().focus().undo().run()}><Icon.Undo size={ICON} /></button>
      <button type="button" className={css.tool} disabled={!s.canRedo} title={tr("Redo")} aria-label={tr("Redo")} onMouseDown={(e) => e.preventDefault()} onClick={() => editor.chain().focus().redo().run()}><Icon.Redo size={ICON} /></button>
      </span>
      {imageOpen && <InsertImage editor={editor} sheet={sheet} onClose={() => setImageOpen(false)} />}
      {linkOpen && (
        <Dialog title={tr("Link")} onClose={() => setLinkOpen(false)}>
          <form onSubmit={(e) => { e.preventDefault(); applyLink(); }} className={css.linkForm}>
            <input autoFocus value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" aria-label={tr("Web address")} />
            <button type="submit">{tr("Apply")}</button>
            {hasLink && <button type="button" onClick={() => { editor.chain().focus().extendMarkRange("link").unsetLink().run(); setLinkOpen(false); }}>{tr("Remove link")}</button>}
            {/^https?:\/\//i.test(url) && <button type="button" onClick={() => void openWebAddress(url).catch((e: Error) => useUi.getState().say(e.message, true))}>{tr("Open link")}</button>}
            <button type="button" onClick={() => setLinkOpen(false)}>{tr("Cancel")}</button>
          </form>
        </Dialog>
      )}
    </div>
  );
}
