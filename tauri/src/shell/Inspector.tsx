import { useCallback, useEffect, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { Document, DocumentRow, ProjectInfo, ResearchNote } from "../api";
import { RichField } from "../editor/RichField";
import { tr, trf } from "../i18n";
import { snapshotName } from "../views/versionName";
import { useUi } from "../state/ui";
import { useLabels } from "../state/labels";
import css from "./Shell.module.css";

export const STATUSES = ["To do", "Outline", "Draft", "In progress", "Revised", "Final"];
const MEDIA: [string, () => string][] = [["Prose", () => tr("Prose")], ["Screenplay", () => tr("Screenplay")], ["StagePlay", () => tr("Stage play")], ["TvScript", () => tr("TV script")], ["Note", () => tr("Note")]];
type Tab = "document" | "notes" | "versions";

/** Reads one document in full and again whenever the project changes. */
function useDocument(id: string): [Document | null, () => void] {
  const [doc, setDoc] = useState<Document | null>(null);
  const load = useCallback(() => {
    api.documentGet({ id }).then(setDoc, () => setDoc(null));
  }, [id]);
  useEffect(() => {
    setDoc(null);
    load();
    const stop = onProjectChanged(load);
    return () => void stop.then((f) => f());
  }, [id, load]);
  return [doc, load];
}

/** The right-hand panel: Document, Notes and Versions of the selected document (as in the egui inspector). */
export function Inspector({ row, info, pages }: { row: DocumentRow | undefined; info: ProjectInfo | null; pages: number | null }) {
  const [tab, setTab] = useState<Tab>("document");
  if (!row) return <p className={css.muted}>{tr("Select a document to see its details.")}</p>;
  const tabs: [Tab, string][] = [["document", tr("Document")], ["notes", tr("Notes")], ["versions", tr("Versions")]];
  return (
    <div className={css.inspectorBody}>
      <div className={css.tabs} role="tablist">
        {tabs.map(([id, label]) => (
          <button key={id} type="button" role="tab" aria-selected={tab === id} className={css.tab} onClick={() => setTab(id)}>{label}</button>
        ))}
      </div>
      <DocumentPanes key={row.id} row={row} info={info} pages={pages} tab={tab} />
    </div>
  );
}

function DocumentPanes({ row, info, pages, tab }: { row: DocumentRow; info: ProjectInfo | null; pages: number | null; tab: Tab }) {
  const [doc, reload] = useDocument(row.id);
  const say = useUi((s) => s.say);
  const labels = useLabels((st) => st.labels);
  const update = (args: Parameters<typeof api.documentUpdate>[0]) => api.documentUpdate({ ...args, id: row.id }).then(reload, (e: Error) => say(e.message, true));
  if (!doc) return null;
  const pictures: string[] = [];
  for (const para of doc.content.paragraphs) {
    for (const part of para.content) {
      if (part.type === "image") pictures.push(part.alt_text || part.caption || trf("Picture {n}", { n: pictures.length + 1 }));
    }
  }
  const readMinutes = Math.ceil(row.words / 238);
  if (tab === "document") {
    return (
      <>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Status")}</span>
          <select value={doc.status} onChange={(e) => void update({ id: row.id, status: e.target.value })}>
            {!STATUSES.includes(doc.status) && <option value={doc.status}>{doc.status}</option>}
            {STATUSES.map((s) => <option key={s} value={s}>{tr(s)}</option>)}
          </select>
        </label>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Label")}</span>
          <select value={doc.label} onChange={(e) => void update({ id: row.id, label: e.target.value })}>
            {doc.label && !labels.includes(doc.label) && <option value={doc.label}>{doc.label}</option>}
            <option value="">{tr("None")}</option>
            {labels.map((s) => <option key={s} value={s}>{s}</option>)}
          </select>
        </label>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Format")}</span>
          <select value={doc.medium} aria-label={tr("Format")} onChange={(e) => void update({ id: row.id, medium: e.target.value })}>
            {MEDIA.map(([m, label]) => <option key={m} value={m}>{label()}</option>)}
          </select>
        </label>
        <div className={css.field}>
          <span className={css.factLabel}>{tr("Synopsis")}</span>
          <RichField
            key={`syn-${row.id}`}
            label={tr("Synopsis")}
            placeholder={tr("One or two sentences about this piece…")}
            value={doc.synopsis}
            load={() => api.documentGet({ id: row.id }).then((d) => d.synopsis)}
            save={(synopsis) => api.documentUpdate({ id: row.id, synopsis }).then(() => undefined)}
          />
        </div>
        <label className={css.check} title={tr("Off leaves this document out of the compiled book altogether, like notes to self.")}><input type="checkbox" checked={doc.include_in_export} onChange={(e) => void update({ id: row.id, include_in_export: e.target.checked })} />{tr("Include in compile")}</label>
        <label className={css.check} title={tr("Whether this document appears as a line in the table of contents.")}><input type="checkbox" checked={doc.list_in_contents} onChange={(e) => void update({ id: row.id, list_in_contents: e.target.checked })} />{tr("List in Contents")}</label>
        <label className={css.check} title={tr("Prints this document’s title above its text. Switch it off when the text already begins with its own heading.")}><input type="checkbox" checked={doc.show_title} onChange={(e) => void update({ id: row.id, show_title: e.target.checked })} />{tr("Print title above text")}</label>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Word target")}</span>
          <input type="number" min={0} defaultValue={doc.word_target} key={doc.word_target} onBlur={(e) => void update({ id: row.id, word_target: Math.max(0, Math.floor(Number(e.target.value) || 0)) })} />
        </label>
        <div className={css.stats}>
          <span><b>{row.words}</b> {tr("words")}</span>
          <span><b>{row.pages ?? pages ?? "—"}</b> {(row.pages ?? pages) === 1 ? tr("page") : tr("pages")}</span>
          <span><b>{trf("{n}m", { n: readMinutes })}</b> {tr("read")}</span>
        </div>
        {pictures.length > 0 && (
          <div className={css.field}>
            <span className={css.factLabel}>{tr("Pictures in this document")}</span>
            <ul className={css.muted} style={{ margin: 0, paddingLeft: 18 }}>
              {pictures.map((p, i) => <li key={i}>{p}</li>)}
            </ul>
          </div>
        )}
        <button type="button" className={css.link} onClick={() => useUi.getState().setStatsOpen(true)}>{tr("Detailed statistics…")}</button>
        <p className={css.muted}>{trf("Created {date}", { date: doc.created.slice(0, 10) })} · {trf("Edited {date}", { date: doc.updated.slice(0, 10) })}</p>
      </>
    );
  }
  if (tab === "notes") {
    return (
      <>
        <div className={css.field}>
          <span className={css.factLabel}>{tr("Author's notes")}</span>
          <RichField
            key={`notes-${row.id}`}
            label={tr("Author's notes")}
            placeholder={tr("Intentions, questions, things to fix…")}
            value={doc.notes}
            load={() => api.documentGet({ id: row.id }).then((d) => d.notes)}
            save={(notes) => api.documentUpdate({ id: row.id, notes }).then(() => undefined)}
          />
        </div>
        <div className={css.field}>
          <span className={css.factLabel}>{tr("Logline")}</span>
          <p className={css.muted}>{info?.logline || "—"}</p>
        </div>
        <MentionedResearch doc={doc} />
      </>
    );
  }
  return <Versions doc={doc} reload={reload} />;
}

function Versions({ doc, reload }: { doc: Document; reload: () => void }) {
  const say = useUi((s) => s.say);
  const [name, setName] = useState("");
  const take = () =>
    api.documentSnapshot({ id: doc.id, name: name.trim() || undefined }).then(
      () => {
        setName("");
        reload();
        say(tr("Version saved"));
      },
      (e: Error) => say(e.message, true),
    );
  const restore = (id: string) => api.snapshotRestore({ document_id: doc.id, id }).then(() => say(tr("Version restored")), (e: Error) => say(e.message, true));
  const list = doc.snapshots; // newest first
  return (
    <>
      <div className={css.field}>
        <span className={css.factLabel}>{tr("Save a version")}</span>
        <form onSubmit={(e) => { e.preventDefault(); void take(); }} className={css.row2}>
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder={tr("Name this version…")} aria-label={tr("Version name")} />
          <button type="submit">{tr("Take snapshot")}</button>
        </form>
      </div>
      <span className={css.factLabel}>{tr("Document versions")}</span>
      {list.length === 0 && <p className={css.muted}>{tr("No snapshots yet. Take one before a big revision.")}</p>}
      <ul className={css.versions}>
        {list.map((s, i) => (
          <li key={s.id}>
            <span className={css.versionName}>{snapshotName(s.name, s.auto)}{i === 0 && <em> · {tr("latest")}</em>}</span>
            <span className={css.muted}>{s.created.slice(0, 16).replace("T", " ")} · {trf("{n} words", { n: s.words })}</span>
            <button type="button" onClick={() => void restore(s.id)}>{tr("Restore")}</button>
          </li>
        ))}
      </ul>
    </>
  );
}

/** Research notes that this document links to (`note:<id>`) or names by title; click one to open it in Research. */
function MentionedResearch({ doc }: { doc: Document }) {
  const [notes, setNotes] = useState<ResearchNote[]>([]);
  useEffect(() => void api.researchList().then(setNotes, () => {}), [doc.id]);
  const text = JSON.stringify(doc.content).toLowerCase();
  const found = notes.filter((n) => n.id !== doc.id && (text.includes(`note:${n.id}`) || (n.title.trim().length >= 3 && text.includes(n.title.trim().toLowerCase()))));
  return (
    <div className={css.field}>
      <span className={css.factLabel}>{tr("Research mentioned here")}</span>
      {found.length === 0 && <p className={css.muted}>{tr("No research note is named in this document.")}</p>}
      {found.slice(0, 6).map((n) => (
        <button key={n.id} type="button" className={css.link} title={tr("Open in Research")} onClick={() => { useUi.getState().select(n.id); useUi.getState().setView("research"); }}>{n.title || tr("Untitled")}</button>
      ))}
    </div>
  );
}
