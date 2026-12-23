import { useCallback, useEffect, useMemo, useState } from "react";
import { api, ITEM_KINDS, onProjectChanged } from "../api";
import type { DatabaseItem, ItemDetail, ItemKind } from "../api";
import { confirm } from "../api/dialogs";
import { RichField } from "../editor/RichField";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { ReportButtons } from "./Report";
import css from "./views.module.css";

const swatch = (n: number) => (n === 0 ? "var(--border)" : `hsl(${(n * 47) % 360} 55% 60%)`);

/** An item's tags as chips: Enter or a comma adds one, × (or Backspace on an empty box) removes it. */
function TagField({ tags, onChange }: { tags: string[]; onChange: (tags: string[]) => void }) {
  const [text, setText] = useState("");
  const add = (value: string) => {
    const fresh = value.split(",").map((t) => t.trim().replace(/^#/, "")).filter((t) => t && !tags.includes(t));
    setText("");
    if (fresh.length) onChange([...tags, ...fresh]);
  };
  return (
    <div className={css.formRow}>
      <span>{tr("Tags")}</span>
      <div className={css.tags} style={{ flex: 1 }}>
        {tags.map((t) => (
          <span key={t} className={css.chip}>#{t}<button type="button" aria-label={trf("Remove {name}", { name: t })} onClick={() => onChange(tags.filter((x) => x !== t))}>×</button></span>
        ))}
        <input
          value={text}
          aria-label={tr("Tags")}
          placeholder={tr("Add a tag…")}
          onChange={(e) => (e.target.value.includes(",") ? add(e.target.value) : setText(e.target.value))}
          onKeyDown={(e) => {
            if (e.key === "Enter") { e.preventDefault(); add(text); }
            else if (e.key === "Backspace" && !text && tags.length) onChange(tags.slice(0, -1));
          }}
          onBlur={() => add(text)}
        />
      </div>
    </div>
  );
}

/** The story database: characters, places, events, props and custom items with tags, notes and where they appear. */
export function Database() {
  const { select, setView, say } = useUi();
  const [items, setItems] = useState<DatabaseItem[]>([]);
  const [chosen, setChosen] = useState<string | null>(useUi.getState().itemToOpen);
  useEffect(() => { if (useUi.getState().itemToOpen) useUi.getState().setItemToOpen(null); }, []);
  const [detail, setDetail] = useState<ItemDetail | null>(null);
  const [kind, setKind] = useState<ItemKind | "">("");
  const [tag, setTag] = useState("");
  const [query, setQuery] = useState("");
  const fail = (e: Error) => say(e.message, true);
  const load = useCallback(() => void api.itemList().then((r) => setItems(r.items), fail), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    load();
    const stop = onProjectChanged(load);
    return () => void stop.then((f) => f());
  }, [load]);
  useEffect(() => {
    if (!chosen) return setDetail(null);
    void api.itemGet({ id: chosen }).then(setDetail, () => setDetail(null));
  }, [chosen, items]);
  const tags = useMemo(() => [...new Set(items.flatMap((i) => i.tags))].sort(), [items]);
  const shown = items.filter((i) => {
    const q = query.trim().toLowerCase();
    return (!kind || i.kind === kind) && (!tag || i.tags.includes(tag)) && (!q || `${i.title} ${i.tags.join(" ")}`.toLowerCase().includes(q));
  });
  const add = () => void api.itemAdd({ kind: kind || "Character", title: tr("New item") }).then(({ id }) => setChosen(id), fail);
  // Only a project with scripts has character cues to read.
  const [hasScripts, setHasScripts] = useState(false);
  useEffect(() => void api.documentList().then((rows) => setHasScripts(rows.some((r) => r.kind !== "Folder" && ["Screenplay", "StagePlay", "TvScript"].includes(r.medium))), () => {}), []);
  const fromCues = () =>
    void api.itemFromCues().then((r) => say(r.added?.length ? trf("{n} characters added", { n: r.added.length }) : tr("Every name in the scripts' cues is already in the Database.")), fail);
  const current = detail?.item;
  const update = (change: Parameters<typeof api.itemUpdate>[0]) => void api.itemUpdate(change).catch(fail);
  const remove = async () => {
    if (!current || !(await confirm(trf("Delete “{title}”?", { title: current.title }), tr("Delete"), tr("Cancel"), tr("Delete")))) return;
    void api.itemDelete({ id: current.id }).then(() => setChosen(null), fail);
  };
  /** Opens the document with the caret where the item is first named. */
  const open = (a: ItemDetail["appearances"][number]) => {
    select(a.doc_id);
    if (a.in_research) return setView("research");
    setView("write");
    if (a.paragraph !== null && a.offset !== null) useUi.getState().setCaretAt({ docId: a.doc_id, paragraph: a.paragraph, offset: a.offset });
  };

  return (
    <section className={css.page} style={{ display: "flex", gap: 16, maxWidth: "none", width: "100%", minHeight: 0 }}>
      <div style={{ width: 280, flex: "none" }}>
        <div className={css.head}>
          <h1>{tr("Database")}</h1>
          <div className={css.tools}>
            <button type="button" className={css.primary} onClick={add}>{tr("+ New item")}</button>
          </div>
        </div>
        <div className={css.tools} style={{ marginLeft: 0, marginBottom: 8 }}>
          <ReportButtons report="database" ids={shown.map((i) => i.id)} />
        </div>
        {hasScripts && (
          <div className={css.tools} style={{ marginLeft: 0 }}>
            <button type="button" title={tr("Add a character for each name in the scripts' cues that is not in the Database yet")} onClick={fromCues}>{tr("Characters from scripts")}</button>
          </div>
        )}
        <input type="search" value={query} placeholder={tr("Search the database")} aria-label={tr("Search the database")} onChange={(e) => setQuery(e.target.value)} style={{ width: "100%", marginTop: 8 }} />
        <div className={css.chips}>
          <button type="button" aria-pressed={kind === ""} onClick={() => setKind("")}>{trf("All {n}", { n: items.length })}</button>
          {ITEM_KINDS.filter((k) => items.some((i) => i.kind === k)).map((k) => (
            <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(k)}>{k}</button>
          ))}
        </div>
        {tags.length > 0 && (
          <div className={css.chips}>
            {tags.map((t) => <button key={t} type="button" aria-pressed={tag === t} onClick={() => setTag(tag === t ? "" : t)}>#{t}</button>)}
          </div>
        )}
        {items.length === 0 && <p className={css.muted}>{tr("Nothing catalogued yet")}</p>}
        <ul className={css.list}>
          {shown.map((i) => (
            <li key={i.id}>
              <button type="button" aria-selected={i.id === chosen} onClick={() => setChosen(i.id)}>
                <strong><span className={css.dot} style={{ background: swatch(i.color) }} />{i.title || tr("Untitled")}</strong>
                <span>{[i.kind, ...i.tags.map((t) => `#${t}`)].join(" · ")}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div style={{ flex: 1, minWidth: 0 }} key={current?.id}>
        {current && detail ? (
          <>
            <div className={css.tools} style={{ marginLeft: 0, flexWrap: "wrap", marginBottom: 8 }}>
              <input defaultValue={current.title} aria-label={tr("Title")} placeholder={tr("Title")} onBlur={(e) => e.target.value !== current.title && update({ id: current.id, title: e.target.value })} style={{ font: "700 var(--text-title) var(--font-ui)", minWidth: 220 }} />
              <select aria-label={tr("Kind")} value={current.kind} onChange={(e) => update({ id: current.id, kind: e.target.value as ItemKind })}>
                {ITEM_KINDS.map((k) => <option key={k}>{k}</option>)}
              </select>
              <span role="group" aria-label={tr("Colour")}>
                {[0, 1, 2, 3, 4, 5, 6, 7].map((c) => (
                  <button key={c} type="button" aria-pressed={current.color === c} aria-label={trf("Colour {n}", { n: c })} onClick={() => update({ id: current.id, color: c })} className={css.swatch} style={{ background: swatch(c) }} />
                ))}
              </span>
              <button type="button" style={{ marginLeft: "auto" }} onClick={() => void remove()}>{tr("Delete")}</button>
            </div>
            <TagField tags={current.tags} onChange={(next) => update({ id: current.id, tags: next })} />
            {tags.some((t) => !current.tags.includes(t)) && (
              <div className={css.tools} style={{ marginLeft: 0, marginTop: 8, flexWrap: "wrap" }}>
                <span className={css.muted}>{tr("Used elsewhere:")}</span>
                {tags.filter((t) => !current.tags.includes(t)).slice(0, 12).map((t) => (
                  <button key={t} type="button" title={tr("Add this tag")} onClick={() => update({ id: current.id, tags: [...current.tags, t] })}>+ #{t}</button>
                ))}
              </div>
            )}
            <RichField label={tr("Notes")} placeholder={tr("Notes")} value={current.notes} load={async () => (await api.itemGet({ id: current.id })).item.notes} save={(notes) => api.itemUpdate({ id: current.id, notes }).then(() => undefined)} />
            <h2 className={css.group}>{tr("Linked from")}</h2>
            {detail.linked_from.length === 0 ? <p className={css.muted}>{tr("Nothing links here")}</p> : (
              <ul className={css.list}>{detail.linked_from.map((l) => <li key={l.id}><button type="button" onClick={() => setChosen(l.id)}><strong>{l.title}</strong></button></li>)}</ul>
            )}
            <h2 className={css.group}>{tr("Appearances")}</h2>
            {detail.appearances.length === 0 ? <p className={css.muted}>{tr("Not mentioned in the writing yet")}</p> : (
              <ul className={css.list}>
                {detail.appearances.map((a) => (
                  <li key={a.doc_id}><button type="button" onClick={() => open(a)}><strong>{a.title}{a.by_link ? " · @" : ""}</strong><span>{a.excerpt}</span></button></li>
                ))}
              </ul>
            )}
          </>
        ) : (
          <p className={css.muted}>{tr("Select an item, or add one.")}</p>
        )}
      </div>
    </section>
  );
}
