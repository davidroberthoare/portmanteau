import { Corkboard } from "../views/Corkboard";
import { CommandDesk } from "../views/CommandDesk";
import { Compile } from "../views/Compile";
import { Versions } from "../views/Versions";
import { Project } from "../views/Project";
import { Search } from "../views/Search";
import { Database } from "../views/Database";
import { Research } from "../views/Research";
import { Outline } from "../views/Outline";
import { Settings } from "../views/Settings";
import { PagedDocument } from "../preview/PagedDocument";
import { useSettings } from "../state/settings";
import { useEffect, useMemo, useRef, useState, type PointerEvent } from "react";
import { api } from "../api";
import type { DocumentRow } from "../api";
import { askSaveBeforeQuit, confirm, onCloseRequested, pickProjectFolder, pickSavePath, pickZip, setWindowTitle } from "../api/dialogs";
import { trf, tr } from "../i18n";
import { withoutCustom } from "../views/Settings";
import { savedSession, useUi, VIEWS } from "../state/ui";
import { SidePane } from "./SidePane";
import { ProseEditor } from "../editor/ProseEditor";
import { Binder } from "./Binder";
import { FileMenu } from "./FileMenu";
import { Inspector } from "./Inspector";
import { NewProjectDialog } from "./NewProjectDialog";
import { projectActions } from "./projectActions";
import { EditMenu, HelpMenu, InsertMenu, ViewMenu } from "./Menus";
import { RecoveryDialog } from "./RecoveryDialog";
import { ImportDialog } from "./ImportDialog";
import { GoalMeter, StatsWindow } from "./StatsWindow";
import { Rail, viewLabel } from "./Rail";
import css from "./Shell.module.css";
import { useProjectData } from "./useProjectData";

/** A drag handle on a panel edge; `side` says which way growing the panel moves the pointer. */
function Grip({ panel, side, from: startWidth }: { panel: "binder" | "inspector" | "split"; side: 1 | -1; from?: () => number }) {
  const resize = useUi((s) => s.resize);
  const start = (e: PointerEvent<HTMLDivElement>) => {
    const from = e.clientX;
    const width = startWidth ? startWidth() : panel === "binder" ? useUi.getState().binderWidth : useUi.getState().inspectorWidth;
    const move = (m: globalThis.PointerEvent) => resize(panel, width + side * (m.clientX - from));
    const up = () => {
      resize(panel, useUi.getState()[panel === "binder" ? "binderWidth" : panel === "split" ? "splitWidth" : "inspectorWidth"], true);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return <div className={`${css.grip} ${panel === "inspector" ? css.inspectorGrip : ""}`} onPointerDown={start} role="separator" aria-orientation="vertical" />;
}

/** Previous and next document in binder order, a small strip at the foot of the page (optional in Settings). */
function Neighbours({ rows, id }: { rows: DocumentRow[]; id: string }) {
  const list = rows.filter((r) => r.kind !== "Folder");
  const at = list.findIndex((r) => r.id === id);
  const go = (r: DocumentRow | undefined) => r && useUi.getState().select(r.id);
  const prev = at > 0 ? list[at - 1] : undefined;
  const next = at >= 0 ? list[at + 1] : undefined;
  if (!prev && !next) return null;
  return (
    <nav className={css.neighbours} aria-label={tr("Neighbouring documents")}>
      <button type="button" disabled={!prev} onClick={() => go(prev)}>{prev ? `‹ ${prev.title || tr("Untitled")}` : "‹"}</button>
      <button type="button" disabled={!next} onClick={() => go(next)}>{next ? `${next.title || tr("Untitled")} ›` : "›"}</button>
    </nav>
  );
}

export function Shell() {
  const { focus, setFocus, view, selectedId, binderWidth, inspectorWidth, message, say, searchText, setSearchText, setView, compileFormat, split, setSplit, pinned, setPinned } = useUi();
  const { info, rows, pages, app, error, refresh } = useProjectData();
  const [newOpen, setNewOpen] = useState(false);
  const prefs = useSettings((st) => st.settings);
  // Loaded once: choosing another language restarts the shell (App keys it) and must not re-read the old file.
  useEffect(() => { if (!useSettings.getState().settings) void api.appInfo().then((i) => useSettings.getState().load(i.options.theme), () => {}); }, []);
  const live = useMemo(() => ({ info, app }), [info, app]);
  const actions = useMemo(
    () => projectActions({
      info: () => live.info, app: () => live.app,
      projectNew: async (a) => {
        await api.projectNew(a);
        // A new project starts with the writer's saved style defaults.
        await api.styleDefaultsGet().then((d) => api.styleUpdate(withoutCustom(d))).catch(() => {});
      }, projectOpen: api.projectOpen, projectSave: api.projectSave,
      projectPack: api.projectPack, projectOpenZip: api.projectOpenZip, pickZip,
      pickFolder: pickProjectFolder, pickSavePath, confirm, say, refresh,
    }),
    [live, say, refresh],
  );
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      const k = e.key.toLowerCase();
      if (e.altKey && e.code === "KeyF") { if (useUi.getState().view === "write") window.dispatchEvent(new CustomEvent("pm-insert", { detail: "note" })); }
      else if (k === "s") void (e.shiftKey ? actions.saveAs() : actions.save());
      else if (k === "o") void actions.openFolder();
      else if (k === "n") setNewOpen(true);
      else if (k === "f" && e.shiftKey) setView("search");
      else if (k === "e" && e.shiftKey) setView("compile");
      else return;
      e.preventDefault();
    };
    const focusKey = (e: KeyboardEvent) => {
      if (e.key === "F11") { e.preventDefault(); setFocus(!useUi.getState().focus); }
      else if (e.key === "Escape" && useUi.getState().focus) setFocus(false);
    };
    window.addEventListener("keydown", keys);
    window.addEventListener("keydown", focusKey);
    return () => {
      window.removeEventListener("keydown", keys);
      window.removeEventListener("keydown", focusKey);
    };
  }, [actions, setView, setFocus]);
  // The window's title follows the project; closing with unsaved work asks first.
  useEffect(() => {
    if (info) setWindowTitle(`${info.dirty ? "• " : ""}${info.title || tr("Untitled")} — Portmanteau`);
  }, [info?.title, info?.dirty]);
  useEffect(() => {
    const stop = onCloseRequested(async () => {
      if (!live.info?.dirty) return true;
      const answer = await askSaveBeforeQuit(tr("The project has unsaved changes."), { save: tr("Save"), discard: tr("Don't save"), cancel: tr("Cancel") }, tr("Unsaved changes"));
      if (answer === "save") { await actions.save(); return !useUi.getState().message?.error; }
      return answer === "discard";
    });
    return () => void stop.then((f) => f());
  }, [actions, live]);
  const selected = rows.find((r) => r.id === selectedId) ?? null;
  // Development aids from the environment (the screenshot tool uses them), applied once.
  const applied = useRef(false);
  useEffect(() => {
    if (applied.current || !app || rows.length === 0) return;
    applied.current = true;
    if (!app.options.shots && !app.options.view && !app.options.doc) {
      const last = savedSession();
      const known = last.doc ? rows.find((r) => r.id === last.doc) : undefined;
      if (last.view && VIEWS.includes(last.view)) useUi.getState().setView(last.view);
      if (known) useUi.getState().select(known.id);
    }
    const view = app.options.view?.toLowerCase();
    const match = VIEWS.find((v) => v === view || viewLabel(v).toLowerCase() === view);
    if (match) useUi.getState().setView(match);
    const wanted = app.options.doc?.toLowerCase();
    const doc = wanted ? rows.find((r) => r.title.toLowerCase().includes(wanted)) : undefined;
    if (doc) useUi.getState().select(doc.id);
  }, [app, rows]);
  // Like egui: open the first chapter (or "Start here") when nothing is selected yet.
  const select = useUi((s) => s.select);
  useEffect(() => {
    // Read the store, not the render's value: the aids above may have chosen a document just now.
    if (!app || rows.length === 0) return;
    const pick = () => {
      if (useUi.getState().selectedId && rows.some((r) => r.id === useUi.getState().selectedId)) return;
      const first = rows.find((r) => r.title.startsWith("Chapter One") || r.title.startsWith("Start here")) ?? rows.find((r) => r.kind !== "Folder");
      if (first) select(first.id);
    };
    if (!useUi.getState().selectedId) return pick();
    // A just-created document is selected a moment before the list that holds it arrives: wait before giving up on it.
    const t = setTimeout(pick, 600);
    return () => clearTimeout(t);
  }, [app, rows, select, selectedId]);
  return (
    <div className={css.shell}>
      <header className={css.topbar}>
        <span className={css.brand}>Portmanteau</span>
        <FileMenu
          recent={app?.recent ?? []}
          onNew={() => setNewOpen(true)}
          onOpen={() => void actions.openFolder()}
          onOpenRecent={(p) => void actions.openPath(p)}
          onSave={() => void actions.save()}
          onSaveAs={() => void actions.saveAs()}
          onImport={() => useUi.getState().setImportOpen(true)}
          onOpenZip={() => void actions.openZip()}
          onPackZip={() => void actions.packZip()}
          onCheckpoint={() => void api.checkpointSave({}).then(() => say(tr("Checkpoint saved")), (e: Error) => say(e.message, true))}
          onCompile={() => setView("compile")}
        />
        <EditMenu selectedId={selectedId} />
        <InsertMenu />
        <ViewMenu />
        <HelpMenu version={app?.version ?? ""} />
        <span className={css.projectTitle}>{info?.title ?? ""}</span>
        {view === "write" && (
          <button type="button" className={css.pagedToggle} aria-pressed={prefs?.paged_view === true} onClick={() => void useSettings.getState().update({ paged_view: !prefs?.paged_view })}>
            {tr("Paged")}
          </button>
        )}
        {view === "write" ? (
          <button type="button" className={css.pagedToggle} aria-pressed={split} title={tr("Open a second editor beside this one, for another document or another part of this one")} onClick={() => setSplit(!split)}>
            {split ? tr("Close split view") : tr("Split view")}
          </button>
        ) : (
          <button type="button" className={css.pagedToggle} aria-pressed={pinned} title={tr("Keep the writing page open beside this one")} onClick={() => setPinned(!pinned)}>
            {pinned ? tr("Hide Editor") : tr("Show Editor")}
          </button>
        )}
        <button
          type="button"
          className={css.pagedToggle}
          title={trf("Compile {format} again with its last settings", { format: compileFormat })}
          onClick={() => void api.exportSettings(compileFormat).then((c) => api.exportRun(compileFormat, c.output_path || undefined)).then((r) => say(trf("Compiled {format}: {n} words", { format: r.format, n: r.words })), (e: Error) => say(e.message, true))}
        >
          {tr("Compile")}
        </button>
        <GoalMeter />
        <input className={css.search} type="search" placeholder={tr("Search the project")} aria-label={tr("Search the project")} value={searchText} onChange={(e) => setSearchText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") setView("search"); }} />
      </header>
      <div className={css.body}>
        <Rail />
        {!focus && view === "write" && prefs?.show_binder !== false && (
          <>
            <aside className={`${css.panel} ${css.binder}`} style={{ width: binderWidth }}>
              <Binder rows={rows} kind={info?.kind} />
            </aside>
            <Grip panel="binder" side={1} />
          </>
        )}
        <main className={css.centre}>
          {focus && (
            <div className={css.focusBar}>
              <button type="button" onClick={() => setFocus(false)}>{tr("Exit focus")}</button>
              <span>{trf("{title} · {count} words", { title: selected?.title || info?.title || "", count: selected?.words ?? 0 })}</span>
            </div>
          )}
          {error && <div className={css.error}>{error}</div>}
          {view === "write" && selected && selected.kind !== "Folder" ? (
            prefs?.paged_view ? (
              <PagedDocument
                docId={selected.id}
                onPick={(paragraph, offset) => {
                  useUi.getState().setCaretAt({ docId: selected.id, paragraph, offset });
                  void useSettings.getState().update({ paged_view: false });
                }}
              />
            ) : (
              <>
                <ProseEditor docId={selected.id} />
                {prefs?.show_neighbours && !focus && <Neighbours rows={rows} id={selected.id} />}
              </>
            )
          ) : view === "corkboard" ? (
            <Corkboard rows={rows} />
          ) : view === "history" ? (
            <Versions />
          ) : view === "project" ? (
            <Project info={info} />
          ) : view === "search" ? (
            <Search />
          ) : view === "database" ? (
            <Database />
          ) : view === "research" ? (
            <Research />
          ) : view === "agent" ? (
            <CommandDesk />
          ) : view === "compile" ? (
            <Compile rows={rows} />
          ) : view === "settings" ? (
            <Settings />
          ) : view === "outline" ? (
            <Outline rows={rows} />
          ) : (
            <section className={css.page}>
              <h1 className={css.heading}>{view === "write" ? (selected?.title || tr("Nothing open")) : viewLabel(view)}</h1>
              <p className={css.muted}>{view === "write" ? (selected?.kind === "Folder" ? tr("Contents") : tr("Select a chapter or scene in the binder to write.")) : tr("This page arrives in a later step.")}</p>
              {view === "write" && selected?.kind === "Folder" && (
                <>
                  <p className={css.muted}>{selected.synopsis}</p>
                  {rows.some((r) => r.parent === selected.id) ? (
                    <ul className={css.folderList}>
                      {rows.filter((r) => r.parent === selected.id).map((r) => (
                        <li key={r.id}>
                          <button type="button" onClick={() => useUi.getState().select(r.id)}>{r.title || tr("Untitled")}</button>
                          <span className={css.muted}>{trf("{words} words", { words: r.words })}</span>
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <p className={css.muted}>{tr("Nothing here yet")}</p>
                  )}
                </>
              )}
              {view === "write" && !selected && (
                <button type="button" onClick={() => void api.documentCreate({ kind: "Chapter", medium: "Prose" }).then((r) => useUi.getState().select(r.id), (e: Error) => say(e.message, true))}>{tr("New chapter")}</button>
              )}
            </section>
          )}
        </main>
        {!focus && selected && selected.kind !== "Folder" && ((view === "write" && split) || (view !== "write" && view !== "research" && pinned)) && (
          <>
            {view === "write" && (
              <Grip panel="split" side={-1} from={() => document.querySelector<HTMLElement>("[data-sidepane]")?.getBoundingClientRect().width ?? 600} />
            )}
            <SidePane rows={rows} mainId={selected.id} split={view === "write"} />
          </>
        )}
        {!focus && view === "write" && prefs?.show_inspector !== false && (
          <>
            <Grip panel="inspector" side={-1} />
            <aside className={`${css.panel} ${css.inspector}`} style={{ width: inspectorWidth }}>
              <Inspector row={selected ?? undefined} info={info} pages={pages} />
            </aside>
          </>
        )}
      </div>
      <StatsWindow />
      <RecoveryDialog />
      <ImportDialog />
      <footer className={css.status}>
        <span className={css.dot} style={{ background: info?.dirty ? "var(--accent)" : "var(--success)" }} />
        <span>{info?.dirty ? tr("Unsaved changes") : tr("All changes saved")}</span>
        <span title={info?.path ?? undefined}>
          {info?.path ?? (app?.welcome ? tr("Welcome project · in memory, not saved yet") : tr("Not saved yet"))}
        </span>
        <span className={css.spacer} />
        {message && <span className={message.error ? css.messageError : undefined}>{message.text}</span>}
        {message?.action && <button type="button" className={css.link} onClick={() => { const a = message.action; say(""); a?.run(); }}>{message.action.label}</button>}
        <span>{trf("{n} words", { n: info?.words ?? 0 })}</span>
        {pages !== null && <span>{trf("{n} pages", { n: pages })}</span>}
      </footer>
      {newOpen && <NewProjectDialog onCreate={(t, k) => void actions.newProject(t, k)} onClose={() => setNewOpen(false)} />}
    </div>
  );
}
