import { useEffect, useRef, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { PageLayout } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { PageView } from "./PagePreview";
import css from "./preview.module.css";

/**
 * The Write page's Paged view: the document's pages exactly as the compile lays them out
 * (read-only). Clicking a line returns to Continuous with the caret at that spot.
 */
export function PagedDocument({ docId, onPick }: { docId: string; onPick: (paragraph: number, offset: number) => void }) {
  const [layout, setLayout] = useState<PageLayout | null>(null);
  const [failed, setFailed] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const say = useUi((s) => s.say);
  useEffect(() => {
    let live = true;
    const load = () => void api.exportLayout({ format: "PDF", document: docId, from: 0, count: 80 }).then(
      (l) => { if (live) { setLayout(l); setFailed(false); } },
      (e: Error) => { if (live) { setFailed(true); say(e.message, true); } },
    );
    load();
    const stop = onProjectChanged(() => { clearTimeout(timer.current); timer.current = setTimeout(load, 500); });
    return () => { live = false; clearTimeout(timer.current); void stop.then((f) => f()); };
  }, [docId, say]);
  if (failed && !layout) return <p style={{ padding: 16 }}>{tr("The pages could not be laid out.")}</p>;
  if (!layout) return <p style={{ padding: 16 }}>{tr("Loading…")}</p>;
  return (
    <div className={css.reading} aria-label={tr("Paged view")}>
      {layout.pages.map((p) => <PageView key={p.index} layout={layout} page={p} onPick={(_, paragraph, offset) => onPick(paragraph, offset)} />)}
      {layout.total_pages > layout.pages.length && <span>{trf("Showing {n} of {total} pages", { n: layout.pages.length, total: layout.total_pages })}</span>}
    </div>
  );
}
