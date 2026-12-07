import type { Editor } from "@tiptap/react";
import { useEffect, useRef } from "react";
import { api } from "../api";
import { checksKey, toIssues, touchedParagraphs, type CheckKind } from "./checks";

/** Quiet time after typing before the changed paragraphs are checked (plan §5.6). */
export const CHECK_DELAY_MS = 600;

interface Options {
  docId: string;
  /** A small field with no document of its own: its paragraphs' text, as the checker should read them. */
  text?: () => string;
  /** Saves pending typing first, so the checker reads what the editor shows. */
  flush: () => Promise<void>;
  grammar: boolean;
  /** Spelling marks are switched on in the preferences. */
  spelling?: boolean;
  /** The spelling language, e.g. `en_CA`; grammar needs English. */
  language: string;
  /** In scripts only these paragraph styles are grammar-checked (action and dialogue). */
  grammarStyles?: string[];
  /** Changes whenever the answers can change (a word added or ignored). */
  generation: number;
}

/**
 * Keeps the spelling and grammar marks up to date: everything once the document opens (and
 * when the language, the dictionary or the grammar switch changes), then only the paragraphs
 * that changed, after a pause in typing.
 */
export function useChecks(editor: Editor | null, o: Options) {
  const opts = useRef(o);
  opts.current = o;
  const pending = useRef<Set<number> | "all">("all");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    if (!editor) return;
    const run = async () => {
      const wanted = pending.current;
      pending.current = new Set();
      const { docId, flush, grammar, language, grammarStyles, spelling: spellingOn = true } = opts.current;
      await flush();
      const doc = editor.state.doc;
      const paragraphs = wanted === "all" ? undefined : [...wanted];
      if (paragraphs && !paragraphs.length) return;
      const apply = (kind: CheckKind, issues: ReturnType<typeof toIssues>) => {
        if (editor.state.doc !== doc) return false; // typed meanwhile: the next pass redoes it
        editor.view.dispatch(editor.state.tr.setMeta(checksKey, { replace: { kind, paragraphs: wanted === "all" ? "all" : paragraphs!, issues } }).setMeta("addToHistory", false));
        return true;
      };
      try {
        const spelling = spellingOn ? await api.spellCheck(opts.current.text ? { text: opts.current.text(), paragraphs } : { id: docId, paragraphs }) : { issues: [] };
        if (!apply("spelling", toIssues(doc, "spelling", spelling.issues))) return void requeue(wanted);
        if (grammar && language.startsWith("en_")) {
          const g = await api.grammarCheck({ id: docId, paragraphs });
          const allowed = (index: number) => !grammarStyles || grammarStyles.includes(doc.maybeChild(index)?.attrs.styleId as string);
          const raw = g.issues.filter((i) => allowed(i.paragraph)).map((i) => ({ paragraph: i.paragraph, start: i.start, end: i.end, word: i.text, message: i.message, fixes: i.fixes }));
          if (!apply("grammar", toIssues(doc, "grammar", raw))) requeue(wanted);
        } else {
          apply("grammar", []);
        }
      } catch {
        /* a check that fails shows no marks rather than an error while typing */
      }
    };
    const requeue = (wanted: Set<number> | "all") => {
      if (wanted === "all" || pending.current === "all") pending.current = "all";
      else wanted.forEach((p) => (pending.current as Set<number>).add(p));
      schedule();
    };
    const schedule = () => {
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void run(), CHECK_DELAY_MS);
    };
    const onTransaction = ({ transaction }: { transaction: Parameters<typeof touchedParagraphs>[0] }) => {
      if (!transaction.docChanged || transaction.getMeta(checksKey)) return;
      if (transaction.before.childCount !== transaction.doc.childCount) pending.current = "all";
      if (pending.current !== "all") touchedParagraphs(transaction).forEach((p) => (pending.current as Set<number>).add(p));
      // Paragraphs shifted by a split or a join: check everything after the first one touched.
      schedule();
    };
    editor.on("transaction", onTransaction);
    pending.current = "all";
    schedule();
    return () => {
      editor.off("transaction", onTransaction);
      clearTimeout(timer.current);
    };
  }, [editor, o.docId, o.grammar, o.spelling, o.language, o.generation]);
}
