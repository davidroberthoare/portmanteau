import { useMemo, useState } from "react";
import { api } from "../api";
import type { DocumentRow } from "../api";
import { movePayload } from "../binder/drop";
import { dragGhost } from "../binder/ghost";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { isScriptMedium, manuscriptRows } from "./manuscript";
import { ReportButtons } from "./Report";
import { FilterBar, passes, StatusSelect, useFilter } from "./Filters";
import css from "./views.module.css";

/** Every chapter and scene as an index card, grouped by part; title and synopsis edit in place; drag to reorder. */
export function Corkboard({ rows }: { rows: DocumentRow[] }) {
  const { selectedId, select, setView, say } = useUi();
  const filter = useFilter();
  const all = useMemo(() => manuscriptRows(rows), [rows]);
  const cards = useMemo(() => all.filter(({ row }) => passes(row, filter)), [all, filter]);
  const [zoom, setZoom] = useState(1);
  const [drag, setDrag] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const fail = (e: Error) => say(e.message, true);
  const groups: { name: string; cards: typeof cards }[] = [];
  for (const c of cards) {
    const last = groups[groups.length - 1];
    if (last && last.name === c.group) last.cards.push(c);
    else groups.push({ name: c.group, cards: [c] });
  }
  const create = () => {
    const at = rows.find((r) => r.id === selectedId);
    const script = at ? isScriptMedium(at.medium) : false;
    void api.documentCreate({ parent: at?.parent ?? undefined, kind: script ? "Scene" : "Chapter", medium: script ? at?.medium : "Prose" }).then(({ id }) => select(id), fail);
  };
  return (
    <section className={css.page} style={{ ["--card" as string]: `${Math.round(230 * zoom)}px` }}>
      <div className={css.head}>
        <h1>{tr("Corkboard")}</h1>
        <div className={css.tools}>
          <button type="button" className={css.primary} onClick={create}>{tr("+ New card")}</button>
          <button type="button" aria-label={tr("Smaller cards")} onClick={() => setZoom((z) => Math.max(0.6, +(z - 0.2).toFixed(1)))}>−</button>
          <button type="button" aria-label={tr("Larger cards")} onClick={() => setZoom((z) => Math.min(1.6, +(z + 0.2).toFixed(1)))}>+</button>
          <FilterBar />
          <ReportButtons report="corkboard" ids={cards.map(({ row }) => row.id)} />
          <span>{trf("{count} cards", { count: cards.length })}</span>
        </div>
        <p>{tr("Every chapter and scene as a card. Edit titles and synopses in place, then drag cards to reorder the story.")}</p>
      </div>
      {cards.length === 0 && (
        <div className={css.empty}>
          <h2>{all.length ? tr("No cards match") : tr("The board is empty")}</h2>
          <p>{all.length ? tr("Change the filters to see more.") : tr("Create a chapter to see it pinned here.")}</p>
        </div>
      )}
      {groups.map((g, i) => (
        <div key={i}>
          {(g.name || groups.length > 1) && <h2 className={css.group}>{g.name || tr("Contents")}</h2>}
          <div className={css.cards}>
            {g.cards.map(({ row }) => (
              <article
                key={row.id}
                className={`${css.card} ${css.cork} ${over === row.id ? css.dropBefore : ""}`}
                aria-selected={selectedId === row.id}
                draggable
                onDragStart={(e) => { setDrag(row.id); e.dataTransfer.setData("text/plain", row.id); dragGhost(e); }}
                onDragEnd={() => { setDrag(null); setOver(null); }}
                onDragOver={(e) => { if (drag && movePayload(rows, drag, row.id, "before")) { e.preventDefault(); setOver(row.id); } }}
                onDrop={(e) => {
                  e.preventDefault();
                  const payload = drag ? movePayload(rows, drag, row.id, "before") : null;
                  setDrag(null);
                  setOver(null);
                  if (payload) void api.documentMove(payload as Parameters<typeof api.documentMove>[0]).catch(fail);
                }}
                onClick={() => select(row.id)}
                onDoubleClick={() => setView("write")}
              >
                <input
                  key={`t${row.id}${row.title}`}
                  defaultValue={row.title}
                  placeholder={row.kind === "Scene" ? tr("Untitled scene") : tr("Untitled chapter")}
                  aria-label={tr("Title")}
                  onBlur={(e) => e.target.value !== row.title && void api.documentUpdate({ id: row.id, title: e.target.value }).catch(fail)}
                />
                <textarea
                  key={`s${row.id}${row.synopsis}`}
                  defaultValue={row.synopsis}
                  placeholder={tr("Synopsis")}
                  aria-label={tr("Synopsis")}
                  onBlur={(e) => e.target.value !== row.synopsis && void api.documentUpdate({ id: row.id, synopsis: e.target.value }).catch(fail)}
                />
                <div className={css.cardFoot}>
                  <span>{row.kind === "Scene" && isScriptMedium(row.medium) ? tr("Scene · script") : row.kind}</span>
                  <span className={css.cardRight}>
                    <StatusSelect status={row.status} onChange={(status) => void api.documentUpdate({ id: row.id, status }).catch(fail)} />
                    {trf("{n} words", { n: row.words })}
                  </span>
                </div>
              </article>
            ))}
          </div>
        </div>
      ))}
    </section>
  );
}
