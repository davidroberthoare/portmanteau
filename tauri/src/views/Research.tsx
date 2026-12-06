import { useCallback, useEffect, useMemo, useState } from "react";
import { api, onProjectChanged, RESEARCH_KINDS } from "../api";
import type { ResearchNote } from "../api";
import { pickFile } from "../api/dialogs";
import { confirm } from "../api/dialogs";
import { ProseEditor } from "../editor/ProseEditor";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./views.module.css";

/** The sourcebook: research notes with a kind, a source, a body and attached files. */
export function Research() {
  const { selectedId, select, say } = useUi();
  const [notes, setNotes] = useState<ResearchNote[]>([]);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("");
  const fail = (e: Error) => say(e.message, true);
  const load = useCallback(() => void api.researchList().then(setNotes, fail), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    load();
    const stop = onProjectChanged(load);
    return () => void stop.then((f) => f());
  }, [load]);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return notes.filter((n) => (!kind || n.kind === kind) && (!q || `${n.title} ${n.source}`.toLowerCase().includes(q)));
  }, [notes, query, kind]);
  const current = notes.find((n) => n.id === selectedId);
  const counts = (k: string) => notes.filter((n) => n.kind === k).length;

  const add = () => void api.researchAdd({ kind: kind || "Note" }).then(({ id }) => select(id), fail);
  const attach = async () => {
    if (!current) return;
    const path = await pickFile(tr("Attach a file"));
    if (path) void api.researchAttach({ id: current.id, path }).catch(fail);
  };
  const remove = async () => {
    if (!current) return;
    if (!(await confirm(trf("Delete “{title}” and its attached files?", { title: current.title || tr("Untitled") }), tr("Delete"), tr("Cancel"), tr("Delete")))) return;
    void api.researchDelete({ id: current.id }).then(() => select(null), fail);
  };

  return (
    <section className={css.page} style={{ display: "flex", gap: 16, maxWidth: "none", width: "100%", minHeight: 0 }}>
      <div style={{ width: 280, flex: "none" }}>
        <div className={css.head}>
          <h1>{tr("Research")}</h1>
          <div className={css.tools}>
            <button type="button" className={css.primary} onClick={add}>{tr("+ New note")}</button>
          </div>
        </div>
        <input type="search" value={query} placeholder={tr("Search research")} aria-label={tr("Search research")} onChange={(e) => setQuery(e.target.value)} style={{ width: "100%", boxSizing: "border-box", padding: 5 }} />
        <div className={css.chips}>
          <button type="button" aria-pressed={kind === ""} onClick={() => setKind("")}>{trf("All {n}", { n: notes.length })}</button>
          {RESEARCH_KINDS.filter((k) => counts(k) > 0).map((k) => (
            <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(k)}>{`${k} ${counts(k)}`}</button>
          ))}
        </div>
        <p className={css.muted}>{trf("{shown} of {total}", { shown: shown.length, total: notes.length })}</p>
        {notes.length === 0 && <p className={css.muted}>{tr("No research yet. Add a note, interview or file.")}</p>}
        <ul className={css.list}>
          {shown.map((n) => (
            <li key={n.id}>
              <button type="button" aria-selected={n.id === selectedId} onClick={() => select(n.id)}>
                <strong>{n.title || tr("Untitled")}</strong>
                <span>{[n.kind, n.source].filter(Boolean).join(" · ")}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column" }}>
        {current ? (
          <>
            <div className={css.tools} style={{ marginLeft: 0, marginBottom: 8, flexWrap: "wrap" }}>
              <label>{tr("Kind")} <select value={current.kind} onChange={(e) => void api.researchUpdate({ id: current.id, kind: e.target.value }).catch(fail)}>
                {RESEARCH_KINDS.map((k) => <option key={k}>{k}</option>)}
              </select></label>
              <label>{tr("Source")} <input key={current.id + current.source} defaultValue={current.source} onBlur={(e) => e.target.value !== current.source && void api.researchUpdate({ id: current.id, source: e.target.value }).catch(fail)} /></label>
              <button type="button" onClick={() => void remove()}>{tr("Delete note")}</button>
            </div>
            <ProseEditor docId={current.id} />
            <div className={css.attachments}>
              <strong>{tr("Attachments")}</strong>
              <button type="button" onClick={() => void attach()}>{tr("Add file…")}</button>
              {current.attachments.length === 0 && <span className={css.muted}>{tr("None")}</span>}
              {current.attachments.map((a) => (
                <span key={a} className={css.chip}>{a} <button type="button" aria-label={trf("Remove {name}", { name: a })} onClick={() => void api.researchDetach({ id: current.id, name: a }).catch(fail)}>×</button></span>
              ))}
            </div>
          </>
        ) : (
          <p className={css.muted}>{tr("Select a research note, or add one.")}</p>
        )}
      </div>
    </section>
  );
}
