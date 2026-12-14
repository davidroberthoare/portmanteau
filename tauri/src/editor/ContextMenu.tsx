import type { Editor } from "@tiptap/react";
import { useEffect } from "react";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import css from "./editor.module.css";

/** The right-click menu of the page: clipboard and selection (the browser's own menu is switched off). */
export function ContextMenu({ editor, x, y, onClose }: { editor: Editor; x: number; y: number; onClose: () => void }) {
  useEffect(() => {
    const away = (e: Event) => {
      if (e instanceof KeyboardEvent && e.key !== "Escape") return;
      onClose();
    };
    window.addEventListener("keydown", away);
    window.addEventListener("pointerdown", away, true);
    window.addEventListener("blur", away);
    return () => {
      window.removeEventListener("keydown", away);
      window.removeEventListener("pointerdown", away, true);
      window.removeEventListener("blur", away);
    };
  }, [onClose]);
  const hasSelection = !editor.state.selection.empty;
  const copyLike = (what: "cut" | "copy") => { editor.commands.focus(); document.execCommand(what); onClose(); };
  const paste = () => {
    onClose();
    editor.commands.focus();
    void navigator.clipboard.readText().then((text) => { if (text) editor.commands.insertContent(text); }, () => useUi.getState().say(tr("No text on the clipboard"), true));
  };
  const left = Math.min(x, window.innerWidth - 200);
  const top = Math.min(y, window.innerHeight - 170);
  return (
    <div className={css.popover} style={{ left, top }} role="menu" aria-label={tr("Edit")} onPointerDown={(e) => e.stopPropagation()}>
      <button type="button" role="menuitem" disabled={!hasSelection} onClick={() => copyLike("cut")}>{tr("Cut")}</button>
      <button type="button" role="menuitem" disabled={!hasSelection} onClick={() => copyLike("copy")}>{tr("Copy")}</button>
      <button type="button" role="menuitem" onClick={paste}>{tr("Paste")}</button>
      <hr />
      <button type="button" role="menuitem" onClick={() => { editor.chain().focus().selectAll().run(); onClose(); }}>{tr("Select all")}</button>
    </div>
  );
}
