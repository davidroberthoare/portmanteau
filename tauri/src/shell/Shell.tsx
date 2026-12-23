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
import { askSaveBeforeQuit, confirm, onCloseRequested, pickProjectFolder, pickSavePath, pickZip, setWindowTitle } from "../api/dialogs";
import { trf, tr } from "../i18n";
import { withoutCustom } from "../views/Settings";
import { savedSession, useUi, VIEWS } from "../state/ui";
import { SharingHelp } from "./SharingHelp";
import { SidePane } from "./SidePane";
import { ProseEditor } from "../editor/ProseEditor";
import { Binder } from "./Binder";
import { FileMenu } from "./FileMenu";
import { Inspector } from "./Inspector";
import { useLabels } from "../state/labels";
import { NewProjectDialog } from "./NewProjectDialog";
import { ProjectsDialog } from "./ProjectsDialog";
import { UpdateDialog } from "./UpdateDialog";
import { useUpdate } from "../state/update";
import { transport } from "../api/transport";
import { projectActions } from "./projectActions";
import { EditMenu, HelpMenu, InsertMenu, ViewMenu } from "./Menus";
import { RecoveryDialog } from "./RecoveryDialog";
import { ImportDialog } from "./ImportDialog";
import { ShareDialog } from "./ShareDialog";
import { ReviewShell } from "./ReviewShell";
import { NewerVersion, OpenLinkDialog, WorkingOn } from "./Exchange";
import { newReplies, openReply, SharedLinks } from "./SharedLinks";
import { sentLinks } from "../share/store";
import { ChangesDialog, CopyWelcome, MissingComments, openSentBack, sendBack, type SentBack } from "./SentBack";
import { GoalMeter, StatsWindow } from "./StatsWindow";
import { Toast } from "./Toast";
import { runCompile, saidCompiled } from "./compiled";
import { Rail, viewLabel } from "./Rail";
import { manuscriptRows } from "../views/manuscript";
import css from "./Shell.module.css";
import logo from "../../src-tauri/icons/64x64.png";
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

export function Shell() {
  const { focus, setFocus, view, selectedId, binderWidth, inspectorWidth, message, say, searchText, setSearchText, setView, compileFormat, split, setSplit, pinned, setPinned } = useUi();
  const { info, rows, pages, app, error, refresh } = useProjectData();
  const [newOpen, setNewOpen] = useState(false);
  const [shareOpen, setShareOpen] = useState(false);
  const [sentBack, setSentBack] = useState<SentBack>(null);
  const [linksOpen, setLinksOpen] = useState(false);
  const [openLinkOpen, setOpenLinkOpen] = useState(false);
  // The copy whose welcome has been read.
  const [welcomed, setWelcomed] = useState("");
  const [projectsOpen, setProjectsOpen] = useState(false);
  const prefs = useSettings((st) => st.settings);
  const update = useUpdate((st) => st.available);
  const updateOpen = useUpdate((st) => st.dialogOpen);
  // Once the preferences are known: a quiet check for a newer version (at most daily, and only if allowed).
  const checked = useRef(false);
  useEffect(() => { if (prefs && !checked.current) { checked.current = true; void useUpdate.getState().checkQuietly(); } }, [prefs]);
  // Loaded once: choosing another language restarts the shell (App keys it) and must not re-read the old file.
  useEffect(() => { if (!useSettings.getState().settings) void api.appInfo().then((i) => useSettings.getState().load(i.options.theme, i.options.lang), () => {}); }, []);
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
      projectOpenData: api.projectOpenData, projects: () => transport().projects,
      pickFolder: pickProjectFolder, pickSavePath, confirm, say, refresh,
    }),
    [live, say, refresh],
  );
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      const k = e.key.toLowerCase();
      // A copy for commenting has no new project, compile or search shortcuts.
      if (live.info?.review && !live.info.review.can_edit && k !== "s" && k !== "o") return;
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
  useEffect(() => { if (info?.labels) useLabels.getState().set(info.labels); }, [info?.labels]);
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
  // Beside Research, the selection is the research note: show the document written in last instead.
  const writingId = useUi((s) => s.writingId);
  const beside = view !== "research" ? selected
    : rows.find((r) => r.id === writingId && r.kind !== "Folder") ?? rows.find((r) => r.title.startsWith("Chapter One") || r.title.startsWith("Start here")) ?? null;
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
      const first = rows.find((r) => r.title.startsWith("Chapter One") || r.title.startsWith("Start here")) ?? manuscriptRows(rows)[0]?.row ?? rows.find((r) => r.kind !== "Folder");
      if (first) select(first.id);
    };
    if (!useUi.getState().selectedId) return pick();
    // A just-created document is selected a moment before the list that holds it arrives: wait before giving up on it.
    const t = setTimeout(pick, 600);
    return () => clearTimeout(t);
  }, [app, rows, select, selectedId]);
  // When a project with links out is opened, one quiet look for anything sent back.
  const projectId = info && !info.review ? info.id : "";
  useEffect(() => {
    if (!projectId) return;
    void newReplies(projectId).then(([first]) => {
      if (first) say(trf("{reader} sent something back", { reader: first.link.reader }), false, { label: tr("Open"), run: () => void openReply(first.link, first.n).then(setSentBack) });
    });
  }, [projectId, say]);
  if (info?.review && !info.review.can_edit) {
    return (
      <>
        <ReviewShell info={info} review={info.review} rows={rows} actions={actions} onProjects={transport().projects ? () => setProjectsOpen(true) : undefined} />
        <NewerVersion review={info.review.id} actions={actions} />
        <SharingHelp />
        {projectsOpen && <ProjectsDialog onClose={() => setProjectsOpen(false)} onOpen={(id) => void actions.openPath(`browser:${id}`)} />}
      </>
    );
  }
  return (
    <div className={`${css.shell} ${focus ? css.focused : ""}`}>
      <header className={css.topbar}>
        <img className={css.brand} src={logo} alt="Portmanteau" title="Portmanteau" width={26} height={26} />
        <FileMenu
          recent={app?.recent ?? []}
          onNew={() => setNewOpen(true)}
          onOpen={() => void actions.openFolder()}
          onOpenRecent={(p) => void actions.openPath(p)}
          onSave={() => void actions.save()}
          onSaveAs={() => void actions.saveAs()}
          onImport={() => useUi.getState().setImportOpen(true)}
          onShare={info?.review ? undefined : () => setShareOpen(true)}
          onSentBack={info?.review ? undefined : () => void openSentBack().then(setSentBack)}
          onLinks={info && !info.review && sentLinks(info.id).length > 0 ? () => setLinksOpen(true) : undefined}
          onOpenZip={() => void actions.openZip()}
          onOpenLink={transport().projects ? undefined : () => setOpenLinkOpen(true)}
          onPackZip={() => void actions.packZip()}
          onCheckpoint={() => void api.checkpointSave({}).then(() => say(tr("Checkpoint saved")), (e: Error) => say(e.message, true))}
          onCompile={() => setView("compile")}
          onProjects={transport().projects ? () => setProjectsOpen(true) : undefined}
        />
        <EditMenu selectedId={selectedId} />
        <InsertMenu />
        <ViewMenu />
        {info?.review && <button type="button" className={css.reviewSend} title={trf("Copy for {reader} to work on", { reader: info.review.reader })} onClick={() => void sendBack(info)}>{tr("Send changes back")}</button>}
        <HelpMenu version={app?.version ?? ""} />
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
          onClick={() => void api.exportSettings(compileFormat).then((c) => runCompile(compileFormat, c.output_path)).then((r) => { if (r) saidCompiled(r); }, (e: Error) => say(e.message, true))}
        >
          {tr("Compile")}
        </button>
        {update && (
          <button type="button" className={css.pagedToggle} title={trf("Portmanteau {version} is ready to install.", { version: update.version })} onClick={() => useUpdate.getState().open(true)}>
            {tr("Update available")}
          </button>
        )}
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
              <span>{trf("{title} · {count} words", { title: selected?.title || info?.title || "", count: selected?.words ?? 0 })}</span>
              <button type="button" onClick={() => setFocus(false)}>{tr("Exit focus")}</button>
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
                <ProseEditor docId={selected.id} rows={prefs?.show_neighbours ? rows : undefined} />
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
              {view === "write" && selected?.kind === "Folder" && selected.parent ? (
                // A folder has no page of its own to rename it on, so its heading is the field.
                <input
                  key={`${selected.id} ${selected.title}`}
                  className={css.headingInput}
                  defaultValue={selected.title}
                  placeholder={tr("Untitled")}
                  aria-label={tr("Title")}
                  autoFocus={!selected.title}
                  onBlur={(e) => e.target.value !== selected.title && void api.documentUpdate({ id: selected.id, title: e.target.value }).catch((err: Error) => say(err.message, true))}
                  onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                />
              ) : (
                <h1 className={css.heading}>{view === "write" ? (selected?.title || tr("Nothing open")) : viewLabel(view)}</h1>
              )}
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
        {!focus && beside && beside.kind !== "Folder" && ((view === "write" && split) || (view !== "write" && pinned)) && (
          <>
            {view === "write" && (
              <Grip panel="split" side={-1} from={() => document.querySelector<HTMLElement>("[data-sidepane]")?.getBoundingClientRect().width ?? 600} />
            )}
            <SidePane rows={rows} mainId={beside.id} split={view === "write"} />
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
      <Toast />
      <StatsWindow />
      <RecoveryDialog />
      <ImportDialog />
      <footer className={css.status}>
        <span className={css.dot} style={{ background: info?.dirty ? "var(--accent)" : "var(--success)" }} />
        {info?.path ? (
          <>
            <span>{info.dirty ? tr("Unsaved changes") : tr("All changes saved")}</span>
            <span title={info.path}>{info.path}</span>
          </>
        ) : (
          <span>{app?.welcome ? tr("Welcome project · in memory, not saved yet") : tr("Not saved yet")}</span>
        )}
        <span className={css.spacer} />
        {info && <WorkingOn info={info} rows={rows} />}
        <span>{trf("{n} words", { n: info?.words ?? 0 })}</span>
        {pages !== null && <span>{pages === 1 ? tr("1 page") : trf("{n} pages", { n: pages })}</span>}
      </footer>
      {updateOpen && <UpdateDialog />}
      {projectsOpen && <ProjectsDialog onClose={() => setProjectsOpen(false)} onOpen={(id) => void actions.openPath(`browser:${id}`)} />}
      {sentBack?.kind === "missing" && <MissingComments missing={sentBack.missing} onClose={() => setSentBack(null)} />}
      {sentBack?.kind === "changes" && <ChangesDialog source={sentBack.source} proposal={sentBack.proposal} onClose={() => setSentBack(null)} />}
      <SharingHelp />
      {info?.review && welcomed !== info.review.id && <CopyWelcome info={info} onClose={() => setWelcomed(info.review!.id)} />}
      {shareOpen && info && (
        <ShareDialog
          rows={rows}
          title={info.title}
          project={info.id}
          readers={info.readers}
          // The record of what was sent is in the project: without it a reply cannot be matched.
          onShared={() => void actions.save()}
          onClose={() => setShareOpen(false)}
        />
      )}
      {linksOpen && info && <SharedLinks project={info.id} documents={new Set(rows.map((r) => r.id))} onSent={() => actions.save()} onClose={() => setLinksOpen(false)} onResult={setSentBack} />}
      {openLinkOpen && <OpenLinkDialog actions={actions} onClose={() => setOpenLinkOpen(false)} />}
      {info?.review && welcomed === info.review.id && <NewerVersion review={info.review.id} actions={actions} />}
      {newOpen && <NewProjectDialog onCreate={(t, k) => void actions.newProject(t, k)} onClose={() => setNewOpen(false)} />}
    </div>
  );
}
