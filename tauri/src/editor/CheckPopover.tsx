import type { Editor } from "@tiptap/react";
import { useEffect, useState } from "react";
import { api } from "../api";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import { checksKey, type Issue } from "./checks";
import css from "./editor.module.css";

export interface Popup {
  issue: Issue;
  x: number;
  y: number;
}

/**
 * What clicking a marked word offers: the dictionary's suggestions (spelling) or the grammar
 * message with its fixes, then Ignore and, for spelling, Add to dictionary.
 */
export function CheckPopover({ editor, popup, onClose, onDictionaryChanged }: { editor: Editor; popup: Popup; onClose: () => void; onDictionaryChanged: () => void }) {
  const say = useUi((s) => s.say);
  const { issue } = popup;
  const [suggestions, setSuggestions] = useState<string[] | null>(issue.kind === "grammar" ? (issue.fixes ?? []) : null);
  useEffect(() => {
    if (issue.kind !== "spelling") return;
    let live = true;
    api.spellSuggest({ word: issue.word, limit: 6 }).then((r) => live && setSuggestions(r.suggestions), () => live && setSuggestions([]));
    return () => {
      live = false;
    };
  }, [issue]);
  useEffect(() => {
    const away = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", away);
    return () => window.removeEventListener("keydown", away);
  }, [onClose]);
  const replace = (text: string) => {
    editor.chain().focus().insertContentAt({ from: issue.from, to: issue.to }, text).run();
    onClose();
  };
  const ignore = () => {
    if (issue.kind === "spelling") {
      void api.spellIgnore({ word: issue.word }).then(onDictionaryChanged, (e: Error) => say(e.message, true));
    } else {
      editor.view.dispatch(editor.state.tr.setMeta(checksKey, { drop: issue }).setMeta("addToHistory", false));
    }
    onClose();
  };
  const add = () => {
    void api.spellAdd({ word: issue.word }).then(onDictionaryChanged, (e: Error) => say(e.message, true));
    onClose();
  };
  return (
    <div className={css.popover} style={{ left: popup.x, top: popup.y }} role="dialog" aria-label={issue.kind === "spelling" ? tr("Spelling") : tr("Grammar")}>
      {issue.message && <p className={css.popoverMessage}>{issue.message}</p>}
      {suggestions === null ? null : suggestions.length === 0 ? (
        <p className={css.popoverMessage}>{tr("No suggestions")}</p>
      ) : (
        suggestions.map((s) => (
          <button key={s} type="button" onClick={() => replace(s)}>{s || tr("(remove)")}</button>
        ))
      )}
      <hr />
      <button type="button" onClick={ignore}>{issue.kind === "spelling" ? tr("Ignore in this project") : tr("Ignore")}</button>
      {issue.kind === "spelling" && <button type="button" onClick={add}>{tr("Add to dictionary")}</button>}
    </div>
  );
}
