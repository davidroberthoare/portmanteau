import { useEditorState, type Editor } from "@tiptap/react";
import { useEffect, useState } from "react";
import { api } from "../api";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import { checksKey, type Issue } from "./checks";
import css from "./editor.module.css";

const keyOf = (i: Issue) => `${i.kind}:${i.from}:${i.to}`;

/**
 * Spelling and grammar in one panel beside the page: every marked place in reading order.
 * Choosing one selects it in the text and offers its fixes, Ignore and Add to dictionary.
 */
export function ChecksPanel({ editor, english, onDictionaryChanged }: { editor: Editor; english: boolean; onDictionaryChanged: () => void }) {
  const say = useUi((s) => s.say);
  const grammar = useUi((s) => s.grammar);
  const toggleGrammar = useUi((s) => s.toggleGrammar);
  const close = useUi((s) => s.setChecksOpen);
  const issues = useEditorState({ editor, selector: ({ editor: e }) => [...(checksKey.getState(e.state) ?? [])].sort((a, b) => a.from - b.from) });
  const [open, setOpen] = useState<string | null>(null);
  const current = issues.find((i) => keyOf(i) === open);
  const [suggestions, setSuggestions] = useState<string[] | null>(null);
  useEffect(() => {
    if (!current) return setSuggestions(null);
    if (current.kind === "grammar") return setSuggestions(current.fixes ?? []);
    let live = true;
    setSuggestions(null);
    api.spellSuggest({ word: current.word, limit: 6 }).then((r) => live && setSuggestions(r.suggestions), () => live && setSuggestions([]));
    return () => void (live = false);
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  const choose = (i: Issue) => {
    setOpen(keyOf(i));
    editor.chain().setTextSelection({ from: i.from, to: i.to }).scrollIntoView().run();
  };
  /** After dealing with one, move on to the next. */
  const moveOn = (done: Issue) => {
    const next = issues.find((i) => i.from > done.from) ?? issues.find((i) => keyOf(i) !== keyOf(done));
    if (next) setOpen(keyOf(next));
  };
  const step = (by: 1 | -1) => {
    if (!issues.length) return;
    const at = issues.findIndex((i) => keyOf(i) === open);
    const next = issues[at < 0 ? (by > 0 ? 0 : issues.length - 1) : (at + by + issues.length) % issues.length];
    choose(next);
  };
  const position = issues.findIndex((i) => keyOf(i) === open) + 1;
  const fail = (e: Error) => say(e.message, true);
  const replace = (i: Issue, text: string) => {
    editor.chain().focus().insertContentAt({ from: i.from, to: i.to }, text).run();
    setOpen(null);
  };
  const ignore = (i: Issue) => {
    moveOn(i);
    if (i.kind === "spelling") void api.spellIgnore({ word: i.word }).then(onDictionaryChanged, fail);
    else editor.view.dispatch(editor.state.tr.setMeta(checksKey, { drop: i }).setMeta("addToHistory", false));
  };
  const add = (i: Issue) => {
    moveOn(i);
    void api.spellAdd({ word: i.word }).then(onDictionaryChanged, fail);
  };
  return (
    <aside className={css.checksPanel} aria-label={tr("Spelling and grammar")}>
      <div className={css.checksHead}>
        <strong>{tr("Spelling and grammar")}</strong>
        <button type="button" className={css.tool} aria-label={tr("Close")} title={tr("Close")} onClick={() => close(false)}>×</button>
      </div>
      {english && (
        <label className={css.checksSwitch}>
          <input type="checkbox" checked={grammar} onChange={toggleGrammar} />
          {tr("Check grammar too")}
        </label>
      )}
      {issues.length > 1 && (
        <div className={css.navButtons} role="group" aria-label={tr("Step through")}>
          <button type="button" className={css.navButton} title={tr("Previous")} aria-label={tr("Previous")} onClick={() => step(-1)}>‹</button>
          <button type="button" className={css.navButton} title={tr("Next")} aria-label={tr("Next")} onClick={() => step(1)}>›</button>
          <span className={css.hint}>{position > 0 ? `${position} / ${issues.length}` : issues.length}</span>
        </div>
      )}
      {issues.length === 0 && <p className={css.hint}>{tr("Nothing to fix.")}</p>}
      <ul className={css.checksList}>
        {issues.map((i) => (
          <li key={keyOf(i)} data-open={keyOf(i) === open || undefined}>
            <button type="button" className={css.checksWord} aria-expanded={keyOf(i) === open} onClick={() => choose(i)}>
              <span className={i.kind === "spelling" ? css.spellMark : css.grammarMark}>{i.word}</span>
              <span className={css.hint}>{i.kind === "spelling" ? tr("Spelling") : tr("Grammar")}</span>
            </button>
            {keyOf(i) === open && (
              <div className={css.checksActions}>
                {i.message && <p className={css.hint}>{i.message}</p>}
                {suggestions?.length === 0 && <p className={css.hint}>{tr("No suggestions")}</p>}
                {suggestions?.map((s) => <button key={s} type="button" onClick={() => replace(i, s)}>{s || tr("(remove)")}</button>)}
                <button type="button" onClick={() => ignore(i)}>{i.kind === "spelling" ? tr("Ignore in this project") : tr("Ignore")}</button>
                {i.kind === "spelling" && <button type="button" onClick={() => add(i)}>{tr("Add to dictionary")}</button>}
              </div>
            )}
          </li>
        ))}
      </ul>
    </aside>
  );
}
