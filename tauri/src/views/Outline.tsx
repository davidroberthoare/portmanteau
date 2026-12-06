import { useMemo, useState } from "react";
import { api } from "../api";
import type { DocumentRow } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { LABELS, STATUSES } from "../shell/Inspector";
import { isScriptMedium, manuscriptRows } from "./manuscript";
import css from "./views.module.css";

type Filter = "all" | "prose" | "script";

/** The manuscript as a table: label, status, length and the Compile flag, editable in place. */
export function Outline({ rows }: { rows: DocumentRow[] }) {
  const { selectedId, select, setView, say } = useUi();
  const [filter, setFilter] = useState<Filter>("all");
  const all = useMemo(() => manuscriptRows(rows), [rows]);
  const shown = all.filter(({ row }) => filter === "all" || (filter === "script") === isScriptMedium(row.medium));
  const total = shown.reduce((n, { row }) => n + row.words, 0);
  const set = (id: string, change: { status?: string; label?: string; include_in_export?: boolean }) => void api.documentUpdate({ id, ...change }).catch((e: Error) => say(e.message, true));
  const options = (list: string[], current: string) => (list.includes(current) ? list : [...list, current]).map((o) => <option key={o} value={o}>{o}</option>);
  return (
    <section className={css.page}>
      <div className={css.head}>
        <h1>{tr("Outline")}</h1>
        <div className={css.tools}>
          <select aria-label={tr("Show")} value={filter} onChange={(e) => setFilter(e.target.value as Filter)}>
            <option value="all">{tr("Everything")}</option>
            <option value="prose">{tr("Prose")}</option>
            <option value="script">{tr("Script")}</option>
          </select>
          <span>{trf("{n} words", { n: total })}</span>
        </div>
      </div>
      <table className={css.table}>
        <thead>
          <tr>
            <th>{tr("Section")}</th><th>{tr("Label")}</th><th>{tr("Status")}</th><th className={css.num}>{tr("Length")}</th><th>{tr("Compile")}</th>
          </tr>
        </thead>
        <tbody>
          {shown.map(({ row, depth }) => (
            <tr key={row.id} aria-selected={selectedId === row.id} onClick={() => select(row.id)} onDoubleClick={() => setView("write")}>
              <td style={{ paddingLeft: 10 + depth * 16 }}>{row.title || tr("Untitled")}</td>
              <td><select aria-label={tr("Label")} value={row.label} onChange={(e) => set(row.id, { label: e.target.value })}>{options(LABELS, row.label)}</select></td>
              <td><select aria-label={tr("Status")} value={row.status} onChange={(e) => set(row.id, { status: e.target.value })}>{options(STATUSES, row.status)}</select></td>
              <td className={css.num}>{trf("{n} words", { n: row.words })}</td>
              <td><input type="checkbox" aria-label={tr("Include in compile")} checked={row.include_in_export} onChange={(e) => set(row.id, { include_in_export: e.target.checked })} /></td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
