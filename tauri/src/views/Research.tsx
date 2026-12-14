import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api, onProjectChanged, RESEARCH_KINDS } from "../api";
import type { ResearchNote } from "../api";
import { confirm, openAttachment, pickFile } from "../api/dialogs";
import { ProseEditor } from "../editor/ProseEditor";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import css from "./views.module.css";

/** What the Source field asks for, by kind (the stored kind stays English). */
function sourceLabel(kind: string): { label: string; hint: string } {
  switch (kind) {
    case "Interview": return { label: tr("Who, and when"), hint: tr("Name, role, date and where it was recorded") };
    case "Data": return { label: tr("Dataset"), hint: tr("Where the figures come from, and the period they cover") };
    case "Archive": return { label: tr("Archive & reference"), hint: tr("Collection, box, folio or catalogue number") };
    case "Image": return { label: tr("Credit"), hint: tr("Photographer, collection, licence") };
    case "Place": return { label: tr("Where"), hint: tr("Address, coordinates or a description of the spot") };
    default: return { label: tr("Source"), hint: tr("Where it came from") };
  }
}

/** A kind's name as shown. */
function kindName(kind: string): string {
  switch (kind) {
    case "Note": return tr("Note");
    case "Interview": return tr("Interview");
    case "Data": return tr("Data");
    case "Archive": return tr("Archive");
    case "Image": return tr("Image");
    case "Place": return tr("Place");
    default: return kind;
  }
}

/** The sourcebook: research notes with a kind, a source, a body and attached files. */
export function Research() {
  const { selectedId, select, say, setView } = useUi();
  const [mentions, setMentions] = useState<{ id: string; title: string }[]>([]);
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
  const noteId = current?.id;
  // Documents that link to the open note (`note:<id>`), found by reading each document's text.
  useEffect(() => {
    setMentions([]);
    if (!noteId) return;
    let live = true;
    void (async () => {
      const rows = await api.documentList();
      const found: { id: string; title: string }[] = [];
      for (const r of rows) {
        if (r.id === noteId || r.kind === "Folder") continue;
        const d = await api.documentGet({ id: r.id }).catch(() => null);
        if (!live) return;
        if (d && JSON.stringify([d.content, d.synopsis, d.notes]).includes(`note:${noteId}`)) found.push({ id: r.id, title: r.title });
      }
      if (live) setMentions(found);
    })().catch(() => undefined);
    return () => { live = false; };
  }, [noteId]);
  const counts = (k: string) => notes.filter((n) => n.kind === k).length;

  const add = () => void api.researchAdd({ kind: kind || "Note" }).then(({ id }) => select(id), fail);
  /** A note from the text on the clipboard: its first line (or a web address, if that is all there is) names it. */
  const paste = async () => {
    let text = "";
    try {
      text = await navigator.clipboard.readText();
    } catch {
      return say(tr("No text on the clipboard"), true);
    }
    if (!text.trim()) return say(tr("Clipboard is empty. Copy some text first."), true);
    const first = text.split("\n").map((l) => l.trim()).find(Boolean) ?? tr("Clipping");
    const source = /^https?:\/\//.test(first) ? first : "";
    void api.researchAdd({ title: first.slice(0, 70), body: text.trim(), kind: kind || "Note", source }).then(({ id }) => select(id), fail);
  };
  // Files dropped on the window become attachments of the open note.
  const currentId = useRef<string | undefined>(undefined);
  currentId.current = current?.id;
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type !== "drop" || !currentId.current) return;
      const id = currentId.current;
      for (const path of e.payload.paths) void api.researchAttach({ id, path }).catch(fail);
    });
    return () => void stop.then((f) => f());
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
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
    <section className={`${css.page} ${css.fill}`} style={{ flexDirection: "row", gap: 16, maxWidth: "none" }}>
      <div style={{ width: 280, flex: "none", overflow: "auto" }}>
        <div className={css.head}>
          <h1>{tr("Research")}</h1>
          <div className={css.tools}>
            <button type="button" className={css.primary} onClick={add}>{tr("+ New note")}</button>
          </div>
        </div>
        <div className={css.tools} style={{ marginLeft: 0 }}>
            <button type="button" title={tr("Make a note from what is on the clipboard")} onClick={() => void paste()}>{tr("Paste clipping")}</button>
        </div>
        <input type="search" value={query} placeholder={tr("Search research")} aria-label={tr("Search research")} onChange={(e) => setQuery(e.target.value)} style={{ width: "100%", marginTop: 8 }} />
        <div className={css.chips}>
          <button type="button" aria-pressed={kind === ""} onClick={() => setKind("")}>{trf("All {n}", { n: notes.length })}</button>
          {RESEARCH_KINDS.filter((k) => counts(k) > 0).map((k) => (
            <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(k)}>{`${kindName(k)} ${counts(k)}`}</button>
          ))}
        </div>
        <p className={css.muted}>{trf("{shown} of {total}", { shown: shown.length, total: notes.length })}</p>
        {notes.length === 0 && <p className={css.muted}>{tr("No research yet. Add a note, interview or file.")}</p>}
        <ul className={css.list}>
          {shown.map((n) => (
            <li key={n.id}>
              <button type="button" aria-selected={n.id === selectedId} onClick={() => select(n.id)}>
                <strong>{n.title || tr("Untitled")}</strong>
                <span>{[kindName(n.kind), n.source].filter(Boolean).join(" · ")}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div style={{ flex: 1, minWidth: 0, minHeight: 0, display: "flex", flexDirection: "column" }}>
        {current ? (
          <>
            <div className={css.tools} style={{ marginLeft: 0, marginBottom: 8, flexWrap: "wrap" }}>
              <label>{tr("Kind")}<select value={current.kind} onChange={(e) => void api.researchUpdate({ id: current.id, kind: e.target.value }).catch(fail)}>
                {RESEARCH_KINDS.map((k) => <option key={k} value={k}>{kindName(k)}</option>)}
              </select></label>
              <label style={{ flex: 1, minWidth: 260 }}>{sourceLabel(current.kind).label}<input style={{ flex: 1, minWidth: 0 }} title={sourceLabel(current.kind).hint} placeholder={sourceLabel(current.kind).hint} key={current.id + current.source} defaultValue={current.source} onBlur={(e) => e.target.value !== current.source && void api.researchUpdate({ id: current.id, source: e.target.value }).catch(fail)} /></label>
              <button type="button" style={{ marginLeft: "auto" }} onClick={() => void remove()}>{tr("Delete note")}</button>
            </div>
            <ProseEditor docId={current.id} bare />
            <div className={css.attachments}>
              <strong>{tr("Attachments")}</strong>
              <button type="button" onClick={() => void attach()}>{tr("Add file…")}</button>
              {current.attachments.length === 0 && <span className={css.muted}>{tr("None")}</span>}
              {current.attachments.map((a) => (
                <figure key={a} className={css.attachment}>
                  <button type="button" className={css.attachmentLink} title={tr("Open")} onClick={() => void openAttachment(current.id, a).catch((e: unknown) => say(String(e), true))}>
                    {/\.(png|jpe?g|gif|webp)$/i.test(a) && <img src={`pm-asset://localhost/research/${encodeURIComponent(current.id)}/${encodeURIComponent(a)}`} alt="" />}
                    <span>{a}</span>
                  </button>
                  <button type="button" className={css.linkButton} aria-label={trf("Remove {name}", { name: a })} title={trf("Remove {name}", { name: a })} onClick={() => void api.researchDetach({ id: current.id, name: a }).catch(fail)}>×</button>
                </figure>
              ))}
            </div>
            <div className={css.attachments}>
              <strong>{tr("Mentioned in")}</strong>
              {mentions.length === 0 && <span className={css.muted}>{tr("Nowhere yet")}</span>}
              {mentions.map((m) => (
                <button key={m.id} type="button" className={css.chip} onClick={() => { setView("write"); select(m.id); }}>{m.title || tr("Untitled")}</button>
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
