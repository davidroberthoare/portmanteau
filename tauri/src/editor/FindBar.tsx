import { TextSelection } from "@tiptap/pm/state";
import type { Editor } from "@tiptap/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./editor.module.css";
import { findKey } from "./find";
import { docCharToPmPos } from "./positions";

/** Find and replace inside the open document (Ctrl/Cmd+F, Ctrl/Cmd+H). Matches come from `search.find`. */
export function FindBar({ editor, docId, flush, replace: withReplace, onClose }: { editor: Editor; docId: string; flush: () => Promise<void>; replace: boolean; onClose: () => void }) {
  const say = useUi((s) => s.say);
  const [query, setQuery] = useState("");
  const [replacement, setReplacement] = useState("");
  const [showReplace, setShowReplace] = useState(withReplace);
  const [opts, setOpts] = useState({ case_sensitive: false, whole_word: false, regex: false });
  const [count, setCount] = useState(0);
  const [current, setCurrent] = useState(0);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => input.current?.select(), []);
  useEffect(() => setShowReplace((v) => v || withReplace), [withReplace]);

  const publish = useCallback(
    (ranges: { from: number; to: number }[], at: number) => {
      editor.view.dispatch(editor.state.tr.setMeta(findKey, { ranges, current: at }).setMeta("addToHistory", false));
      setCount(ranges.length);
      setCurrent(at);
      const r = ranges[at];
      if (r) {
        editor.view.dispatch(editor.state.tr.setSelection(TextSelection.create(editor.state.doc, r.from, r.to)).scrollIntoView().setMeta("addToHistory", false));
      }
    },
    [editor],
  );

  const run = useCallback(
    async (keep = 0) => {
      if (!query) {
        publish([], 0);
        setError("");
        return;
      }
      try {
        await flush();
        const found = await api.searchFind({ query, ...opts, fields: ["Text"], limit: 5000 });
        const doc = editor.state.doc;
        const ranges = found.hits.filter((h) => h.id === docId).map((h) => ({ from: docCharToPmPos(doc, h.start), to: docCharToPmPos(doc, h.end) })).filter((r) => r.to > r.from);
        setError("");
        publish(ranges, Math.min(keep, Math.max(0, ranges.length - 1)));
      } catch (e) {
        setError((e as Error).message);
        publish([], 0);
      }
    },
    [query, opts, editor, docId, flush, publish],
  );
  useEffect(() => {
    const t = setTimeout(() => void run(), 150);
    return () => clearTimeout(t);
  }, [run]);
  useEffect(() => () => void editor.view.dispatch(editor.state.tr.setMeta(findKey, { ranges: [], current: 0 }).setMeta("addToHistory", false)), [editor]);

  const step = (d: number) => {
    const ranges = findKey.getState(editor.state)?.ranges ?? [];
    if (ranges.length) publish(ranges, (current + d + ranges.length) % ranges.length);
  };
  const replaceOne = () => {
    const st = findKey.getState(editor.state);
    const r = st?.ranges[st.current];
    if (!r) return;
    editor.view.dispatch(editor.state.tr.insertText(replacement, r.from, r.to));
    void run(current);
  };
  const replaceAll = () => {
    const ranges = [...(findKey.getState(editor.state)?.ranges ?? [])].reverse();
    if (!ranges.length) return;
    const t = editor.state.tr;
    for (const r of ranges) t.insertText(replacement, r.from, r.to);
    editor.view.dispatch(t);
    say(trf("Replaced {n} matches", { n: String(ranges.length) }));
    void run();
  };
  const toggle = (k: keyof typeof opts) => setOpts((o) => ({ ...o, [k]: !o[k] }));
  const flag = (k: keyof typeof opts, label: string) => (
    <button type="button" className={css.tool} aria-pressed={opts[k]} onClick={() => toggle(k)}>
      {label}
    </button>
  );

  return (
    <div className={css.bar} role="search" onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), onClose(), editor.commands.focus())}>
      <input ref={input} type="text" value={query} placeholder={tr("Find")} aria-label={tr("Find")} autoFocus onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), step(e.shiftKey ? -1 : 1))} />
      {flag("case_sensitive", tr("Case"))}
      {flag("whole_word", tr("Whole word"))}
      {flag("regex", tr("Regex"))}
      <span aria-live="polite">{error ? error : count ? trf("{a} of {b}", { a: String(current + 1), b: String(count) }) : query ? tr("No matches") : ""}</span>
      <button type="button" className={css.tool} aria-label={tr("Previous match")} onClick={() => step(-1)}>↑</button>
      <button type="button" className={css.tool} aria-label={tr("Next match")} onClick={() => step(1)}>↓</button>
      {showReplace ? (
        <>
          <input type="text" value={replacement} placeholder={tr("Replace with")} aria-label={tr("Replace with")} onChange={(e) => setReplacement(e.target.value)} />
          <button type="button" onClick={replaceOne} disabled={!count}>{tr("Replace")}</button>
          <button type="button" onClick={replaceAll} disabled={!count}>{tr("Replace all")}</button>
        </>
      ) : (
        <button type="button" onClick={() => setShowReplace(true)}>{tr("Replace…")}</button>
      )}
      <button type="button" className={css.tool} aria-label={tr("Close")} onClick={onClose}>×</button>
    </div>
  );
}
