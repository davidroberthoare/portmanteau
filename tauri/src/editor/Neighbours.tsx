import { useEffect, useState } from "react";
import { api } from "../api";
import type { DocumentRow } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./editor.module.css";

/** How many paragraphs of a neighbour are worth reading; the strip shows only part of them. */
const PARAGRAPHS = 6;

/**
 * The document before (above the page) or after (below it) in reading order: the end or the start
 * of its real text, as the top or bottom of a page fading away. Clicking it reads on there.
 */
export function useNeighbours(rows: DocumentRow[] | undefined, id: string) {
  const [research, setResearch] = useState<Set<string>>(new Set());
  useEffect(() => void api.researchList().then((r) => setResearch(new Set(r.map((n) => n.id))), () => {}), [id]);
  const list = (rows ?? []).filter((r) => r.id === id || (r.kind !== "Folder" && r.include_in_export && !research.has(r.id)));
  const at = list.findIndex((r) => r.id === id);
  return { prev: at > 0 ? list[at - 1] : undefined, next: at >= 0 ? list[at + 1] : undefined };
}

interface Line { style: string; text: string; index: number }

export function Peek({ row, way, pt }: { row: DocumentRow; way: "previous" | "next"; pt: string }) {
  const [shown, setShown] = useState<{ lines: Line[]; css: string; last: number } | null>(null);
  useEffect(() => {
    let live = true;
    void Promise.all([api.documentGet({ id: row.id }), api.styleCss({ id: row.id })]).then(([doc, style]) => {
      const lines = doc.content.paragraphs
        .map((p, index) => ({ index, style: p.style_id, text: p.content.map((c) => (c.type === "text" ? c.text : "")).join("") }))
        .filter((l) => l.text.trim());
      if (live) setShown({ lines: way === "previous" ? lines.slice(-PARAGRAPHS) : lines.slice(0, PARAGRAPHS), css: style.css, last: doc.content.paragraphs.length - 1 });
    }, () => {});
    return () => void (live = false);
  }, [row.id, row.words, way]);
  const title = row.title || tr("Untitled");
  const caption = way === "previous" ? trf("Previous · {title}", { title }) : trf("Next · {title}", { title });
  const open = () => {
    useUi.getState().select(row.id);
    // Reading on: the caret lands at the end of the one before, at the start of the one after.
    useUi.getState().setCaretAt({ docId: row.id, paragraph: way === "previous" ? Math.max(0, shown?.last ?? 0) : 0, offset: way === "previous" ? Number.MAX_SAFE_INTEGER : 0 });
  };
  return (
    <button type="button" className={`${css.peek} ${way === "previous" ? css.peekAbove : css.peekBelow}`} aria-label={caption} title={caption} onClick={open}>
      {shown && <style>{shown.css}</style>}
      <span className={`pm-editor ${css.peekPage}`} style={{ ["--pt" as string]: pt }}>
        {shown?.lines.map((l) => <p key={l.index} data-style={l.style}>{l.text}</p>)}
      </span>
      <span className={css.peekCaption}>{caption}</span>
    </button>
  );
}
