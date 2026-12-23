import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { api } from "../api";
import type { ReportData, ReportName } from "../api";
import { printPage, saveCsv } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./report.module.css";

const headings = (): Record<string, string> => ({
  part: tr("Part"), title: tr("Title"), kind: tr("Kind"), label: tr("Label"), status: tr("Status"),
  words: tr("Words"), compile: tr("Compile"), synopsis: tr("Synopsis"), tags: tr("Tags"), notes: tr("Notes"),
});

const names = (): Record<ReportName, string> => ({ outline: tr("Outline"), corkboard: tr("Corkboard"), database: tr("Database") });

/** "Print…" and "Export CSV…" for a view; `ids` are the rows it shows, so filters carry over. */
export function ReportButtons({ report, ids }: { report: ReportName; ids: string[] }) {
  const say = useUi((s) => s.say);
  const [sheet, setSheet] = useState<{ data: ReportData; title: string } | null>(null);
  const fail = (e: Error) => say(e.message, true);
  const args = () => ({ report, ids, headings: headings() });
  // The sheet has to be on the page before the dialog reads it.
  useEffect(() => {
    if (sheet) void printPage().catch(fail);
  }, [sheet]); // eslint-disable-line react-hooks/exhaustive-deps

  const print = () =>
    void Promise.all([api.report(args()), api.projectInfo()]).then(([data, info]) => setSheet({ data, title: `${info.title} · ${names()[report]}` }), fail);
  const csv = () =>
    void api.report(args()).then(async (data) => {
      const to = await saveCsv(tr("Export CSV"), data.filename, (path) => api.report({ ...args(), path }), data.csv);
      if (to) say(trf("Saved {file}", { file: to }));
    }).catch(fail);

  return (
    <>
      <button type="button" disabled={!ids.length} onClick={print}>{tr("Print…")}</button>
      <button type="button" disabled={!ids.length} onClick={csv}>{tr("Export CSV…")}</button>
      {sheet && createPortal(<PrintSheet report={report} {...sheet} />, document.body)}
    </>
  );
}

/** What goes on paper; hidden on screen. */
function PrintSheet({ report, title, data }: { report: ReportName; title: string; data: ReportData }) {
  const names = headings();
  const rows = data.rows.map((r) => Object.fromEntries(data.columns.map((c, i) => [c, r[i]])));
  const meta = (values: (string | undefined)[]) => values.filter(Boolean).join(" · ");
  return (
    <div className={css.sheet} data-print-sheet>
      <h1>{title}</h1>
      {report === "outline" ? (
        <table>
          <thead><tr>{data.columns.map((c) => <th key={c}>{names[c]}</th>)}</tr></thead>
          <tbody>{data.rows.map((r, i) => <tr key={i}>{r.map((v, j) => <td key={j}>{v}</td>)}</tr>)}</tbody>
        </table>
      ) : (
        <div className={report === "corkboard" ? css.cards : undefined}>
          {rows.map((r, i) => (
            <article key={i}>
              <h2>{r.title || tr("Untitled")}</h2>
              <p className={css.meta}>
                {report === "corkboard"
                  ? meta([r.part, r.label, r.status, trf("{n} words", { n: r.words })])
                  : meta([r.kind, r.tags])}
              </p>
              <p>{report === "corkboard" ? r.synopsis : r.notes}</p>
            </article>
          ))}
        </div>
      )}
    </div>
  );
}
