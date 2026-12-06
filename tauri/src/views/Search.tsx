import { useCallback, useEffect, useMemo, useState } from "react";
import { api, onProjectChanged } from "../api";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./views.module.css";

type Hit = Awaited<ReturnType<typeof api.searchFind>>["hits"][number];
const GROUPS = [["Manuscript", "Manuscript"], ["Matter", "Front & back matter"], ["Research", "Research"], ["Database", "Database"]] as const;
const FIELDS = [["Text", "Text"], ["Synopsis", "Synopsis"], ["Notes", "Notes"]] as const;

/** Find (and replace) across the manuscript, matter, research and database. Results open with the match selected. */
export function Search() {
  const { searchText, setSearchText, select, setView, setReveal, say } = useUi();
  const [replacement, setReplacement] = useState("");
  const [opts, setOpts] = useState({ case_sensitive: false, whole_word: false, regex: false });
  const [groups, setGroups] = useState<string[]>(GROUPS.map((g) => g[0]));
  const [fields, setFields] = useState<string[]>(FIELDS.map((f) => f[0]));
  const [found, setFound] = useState<{ total: number; hits: Hit[] }>({ total: 0, hits: [] });
  const [error, setError] = useState("");
  const run = useCallback(() => {
    if (!searchText) return setFound({ total: 0, hits: [] });
    api.searchFind({ query: searchText, ...opts, groups, fields, limit: 1000 }).then((r) => { setError(""); setFound(r); }, (e: Error) => { setError(e.message); setFound({ total: 0, hits: [] }); });
  }, [searchText, opts, groups, fields]);
  useEffect(() => {
    const t = setTimeout(run, 200);
    const stop = onProjectChanged(run);
    return () => { clearTimeout(t); void stop.then((f) => f()); };
  }, [run]);
  const byTitle = useMemo(() => {
    const m = new Map<string, { id: string; title: string; kind: string; hits: Hit[] }>();
    for (const h of found.hits) {
      const e = m.get(h.id) ?? { id: h.id, title: h.title, kind: h.kind, hits: [] };
      e.hits.push(h);
      m.set(h.id, e);
    }
    return [...m.values()];
  }, [found]);
  const toggle = (list: string[], set: (l: string[]) => void, k: string) => set(list.includes(k) ? list.filter((x) => x !== k) : [...list, k]);
  const open = (h: Hit) => {
    if (h.kind === "item") return setView("database");
    select(h.id);
    if (h.group === "Research") return setView("research");
    setView("write");
    if (h.field === "Text") setReveal({ docId: h.id, start: h.start, end: h.end });
  };
  const replace = (extra: { id?: string; field?: string; start?: number }) =>
    void api.searchReplace({ query: searchText, replacement, ...opts, groups, fields, ...extra }).then((r) => { say(r.message); run(); }, (e: Error) => say(e.message, true));
  const flag = (k: keyof typeof opts, label: string) => (
    <button type="button" aria-pressed={opts[k]} onClick={() => setOpts({ ...opts, [k]: !opts[k] })}>{label}</button>
  );
  return (
    <section className={css.page}>
      <div className={css.head}>
        <h1>{tr("Search")}</h1>
        <div className={css.chips} style={{ flex: "1 1 100%" }}>
          <input type="search" autoFocus value={searchText} placeholder={tr("Find in the whole project")} aria-label={tr("Find")} onChange={(e) => setSearchText(e.target.value)} style={{ flex: 1, minWidth: 220, padding: 5 }} />
          {flag("case_sensitive", tr("Case"))}
          {flag("whole_word", tr("Whole word"))}
          {flag("regex", tr("Regex"))}
        </div>
        <div className={css.chips} style={{ flex: "1 1 100%" }}>
          {GROUPS.map(([k, label]) => <button key={k} type="button" aria-pressed={groups.includes(k)} onClick={() => toggle(groups, setGroups, k)}>{tr(label)}</button>)}
          <span className={css.muted}>|</span>
          {FIELDS.map(([k, label]) => <button key={k} type="button" aria-pressed={fields.includes(k)} onClick={() => toggle(fields, setFields, k)}>{tr(label)}</button>)}
        </div>
        <div className={css.chips} style={{ flex: "1 1 100%" }}>
          <input value={replacement} placeholder={tr("Replace with")} aria-label={tr("Replace with")} onChange={(e) => setReplacement(e.target.value)} style={{ flex: 1, minWidth: 220, padding: 5 }} />
          <button type="button" disabled={!found.total} onClick={() => replace({})}>{tr("Replace all")}</button>
        </div>
        <p>{error || (searchText ? trf("{total} results in {n} places", { total: found.total, n: byTitle.length }) : tr("Type to search the whole project."))}</p>
      </div>
      {byTitle.map((g) => (
        <div key={g.id}>
          <h2 className={css.group}>{g.title || tr("Untitled")} · {g.hits.length}
            <button type="button" className={css.linkButton} onClick={() => replace({ id: g.id })}>{tr("Replace in this one")}</button>
          </h2>
          <ul className={css.list}>
            {g.hits.map((h, i) => (
              <li key={i}>
                <button type="button" onClick={() => open(h)}>
                  <strong>{h.excerpt}</strong>
                  <span>{h.field} · {h.group}</span>
                </button>
                <button type="button" className={css.linkButton} onClick={() => replace({ id: h.id, field: h.field, start: h.start })}>{tr("Replace")}</button>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}
