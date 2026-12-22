import { useEffect, useRef, useState, type ReactNode } from "react";
import { api } from "../api";
import { filesAvailable, openWebAddress } from "../api/dialogs";
import { updatesSupported } from "../api/updates";
import { useUpdate } from "../state/update";
import { tr, trf } from "../i18n";
import { useSettings } from "../state/settings";
import { useHelp } from "../state/help";
import { useUi, VIEWS, type View } from "../state/ui";
import { mainEditor } from "../editor/active";
import { viewLabel } from "./Rail";
import css from "./Shell.module.css";

export const WIKI_URL = "https://github.com/davidroberthoare/portmanteau/wiki";

/** A top-bar menu: a button that opens a list; Escape or a click elsewhere closes it. */
function Dropdown({ title, children }: { title: string; children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("pointerdown", away);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", away);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  return (
    <div className={css.menuBox} ref={box}>
      <button className={css.menuButton} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>{title}</button>
      {open && <div role="menu" className={css.menu}>{children(() => setOpen(false))}</div>}
    </div>
  );
}

function Item({ label, hint, check, disabled, run, close }: { label: string; hint?: string; check?: boolean; disabled?: boolean; run: () => void; close: () => void }) {
  return (
    <button role={check === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={check} disabled={disabled} className={css.menuItem} onClick={() => { close(); run(); }}>
      <span>{check === undefined ? label : `${check ? "✓ " : "   "}${label}`}</span>
      {hint && <span className={css.rowWords}>{hint}</span>}
    </button>
  );
}

const Rule = () => <div className={css.menuRule} />;

/** Cut, copy and paste for the Write editor from the menu (the keys do the same through the browser). */
function clipboardAction(what: "cut" | "copy" | "paste") {
  const editor = mainEditor();
  if (!editor) return;
  editor.commands.focus();
  if (what === "paste") {
    void navigator.clipboard.readText().then((text) => { if (text) editor.commands.insertContent(text); }, () => useUi.getState().say(tr("No text on the clipboard"), true));
  } else document.execCommand(what);
}

/** Edit: search, snapshot, move the selected document. */
export function EditMenu({ selectedId }: { selectedId: string | null }) {
  const say = useUi((s) => s.say);
  const setView = useUi((s) => s.setView);
  const view = useUi((s) => s.view);
  const fail = (e: Error) => say(e.message, true);
  return (
    <Dropdown title={tr("Edit")}>
      {(close) => (
        <>
          <Item close={close} label={tr("Undo")} hint="Ctrl+Z" disabled={view !== "write"} run={() => mainEditor()?.chain().focus().undo().run()} />
          <Item close={close} label={tr("Redo")} hint="Ctrl+Shift+Z" disabled={view !== "write"} run={() => mainEditor()?.chain().focus().redo().run()} />
          <Rule />
          <Item close={close} label={tr("Cut")} hint="Ctrl+X" disabled={view !== "write"} run={() => clipboardAction("cut")} />
          <Item close={close} label={tr("Copy")} hint="Ctrl+C" disabled={view !== "write"} run={() => clipboardAction("copy")} />
          <Item close={close} label={tr("Paste")} hint="Ctrl+V" disabled={view !== "write"} run={() => clipboardAction("paste")} />
          <Item close={close} label={tr("Select all")} hint="Ctrl+A" disabled={view !== "write"} run={() => mainEditor()?.chain().focus().selectAll().run()} />
          <Rule />
          <Item close={close} label={tr("Find in this document…")} hint="Ctrl+F" disabled={view !== "write"} run={() => window.dispatchEvent(new CustomEvent("pm-find", { detail: false }))} />
          <Item close={close} label={tr("Replace in this document…")} hint="Ctrl+H" disabled={view !== "write"} run={() => window.dispatchEvent(new CustomEvent("pm-find", { detail: true }))} />
          <Item close={close} label={tr("Link…")} hint="Ctrl+K" disabled={view !== "write"} run={() => mainEditor()?.view.dom.dispatchEvent(new Event("pm-link"))} />
          <Rule />
          <Item close={close} label={tr("Search project…")} hint="Ctrl+Shift+F" run={() => setView("search")} />
          <Rule />
          <Item close={close} label={tr("Take snapshot")} disabled={!selectedId} run={() => selectedId && void api.documentSnapshot({ id: selectedId, name: tr("Snapshot") }).then(() => say(tr("Snapshot taken")), fail)} />
          <Item close={close} label={tr("Move document up")} disabled={!selectedId} run={() => selectedId && void api.documentMove({ id: selectedId, direction: "up" }).catch(fail)} />
          <Item close={close} label={tr("Move document down")} disabled={!selectedId} run={() => selectedId && void api.documentMove({ id: selectedId, direction: "down" }).catch(fail)} />
        </>
      )}
    </Dropdown>
  );
}

/** Hands "insert a footnote / picture" to the open Write editor; elsewhere it says where it works. */
function insertInEditor(what: "note" | "image") {
  const ui = useUi.getState();
  if (ui.view !== "write") { ui.say(tr("Open a chapter in Write to insert this.")); return; }
  window.dispatchEvent(new CustomEvent("pm-insert", { detail: what }));
}

/** Insert: new things in the project (a chapter, a research note, a character). */
export function InsertMenu() {
  const say = useUi((s) => s.say);
  const select = useUi((s) => s.select);
  const setView = useUi((s) => s.setView);
  const fail = (e: Error) => say(e.message, true);
  return (
    <Dropdown title={tr("Insert")}>
      {(close) => (
        <>
          <Item close={close} label={tr("Footnote")} hint="Ctrl+Alt+F" run={() => insertInEditor("note")} />
          {filesAvailable() && <Item close={close} label={tr("Image…")} run={() => insertInEditor("image")} />}
          <Rule />
          <Item close={close} label={tr("New chapter")} run={() => void api.documentCreate({ kind: "Chapter", medium: "Prose" }).then(({ id }) => { setView("write"); select(id); }, fail)} />
          <Item close={close} label={tr("New research note")} run={() => void api.researchAdd({}).then(() => { setView("research"); say(tr("Research note added")); }, fail)} />
          <Item close={close} label={tr("New character")} run={() => void api.itemAdd({ kind: "Character", title: tr("New character") }).then(({ id }) => { useUi.getState().setItemToOpen(id); setView("database"); }, fail)} />
        </>
      )}
    </Dropdown>
  );
}

/** View: statistics, panels, focus mode and the page switchers. */
export function ViewMenu() {
  const { settings, update } = useSettings();
  const { setView, setStatsOpen, focus, setFocus } = useUi();
  const say = useUi((s) => s.say);
  const set = (patch: Parameters<typeof update>[0]) => void update(patch).catch((e: Error) => say(e.message, true));
  return (
    <Dropdown title={tr("View")}>
      {(close) => (
        <>
          <Item close={close} label={tr("Writing statistics…")} run={() => setStatsOpen(true)} />
          <Rule />
          <Item close={close} label={tr("Show binder")} check={settings?.show_binder !== false} run={() => set({ show_binder: settings?.show_binder === false })} />
          <Item close={close} label={tr("Show inspector")} check={settings?.show_inspector !== false} run={() => set({ show_inspector: settings?.show_inspector === false })} />
          <Item close={close} label={tr("Focus mode")} hint="F11" check={focus} run={() => setFocus(!focus)} />
          <Rule />
          {VIEWS.map((v: View) => <Item key={v} close={close} label={viewLabel(v)} run={() => setView(v)} />)}
        </>
      )}
    </Dropdown>
  );
}

const SUPPORT_URL = "https://github.com/sponsors/davidroberthoare";
const GITHUB_URL = "https://github.com/davidroberthoare/portmanteau";

/** "If you find this project useful, please {support} its development, or join us on {github}." with both words as links. */
function supportSentence(say: (text: string, error?: boolean) => void) {
  const parts = tr("If you find this project useful, please {support} its development, or join us on {github}.").split(/(\{support\}|\{github\})/);
  const open = (url: string) => void openWebAddress(url).catch((e: Error) => say(e.message, true));
  return parts.map((part, i) =>
    part === "{support}" ? <button key={i} type="button" className={css.link} onClick={() => open(SUPPORT_URL)}>{tr("support")}</button>
    : part === "{github}" ? <button key={i} type="button" className={css.link} onClick={() => open(GITHUB_URL)}>GitHub</button>
    : <span key={i}>{part}</span>);
}

/** Help: the guides on the web and the About window. */
/** Help › Check for Updates…: always asks, and says what it found. */
async function checkUpdates(say: (text: string, error?: boolean) => void) {
  const outcome = await useUpdate.getState().checkNow();
  if (outcome === "available") useUpdate.getState().open(true);
  else say(outcome === "current" ? tr("Portmanteau is up to date.") : tr("Could not check for updates. Are you online?"), outcome === "error");
}

export function HelpMenu({ version }: { version: string }) {
  const ref = useRef<HTMLDialogElement>(null);
  const say = useUi((s) => s.say);
  const [shown, setShown] = useState(false);
  return (
    <>
      <Dropdown title={tr("Help")}>
        {(close) => (
          <>
            <Item close={close} label={tr("How sharing works…")} run={() => useHelp.getState().show("start")} />
            <Item close={close} label={tr("Help and guides…")} run={() => void openWebAddress(WIKI_URL).catch((e: Error) => say(e.message, true))} />
            {updatesSupported() && <Item close={close} label={tr("Check for Updates…")} run={() => void checkUpdates(say)} />}
            <Item close={close} label={tr("About Portmanteau")} run={() => { setShown(true); setTimeout(() => ref.current?.showModal(), 0); }} />
          </>
        )}
      </Dropdown>
      <dialog ref={ref} className={css.dialog} aria-label={tr("About Portmanteau")} onClose={() => setShown(false)}>
        {shown && <>
        <h2 style={{ marginTop: 0 }}>Portmanteau</h2>
        <p>{trf("Version {version}", { version })}</p>
        <p>{tr("A writing studio for novelists, playwrights and screenwriters. It works on your computer and keeps your writing in your own files.")}</p>
        <ul>
          {[tr("Binder, corkboard and outline for long-form structure"), tr("Prose and screenplay editors with typed elements"), tr("Research, a story database and structured planning"), tr("Snapshots, checkpoints, version comparison and restore"), tr("PDF, EPUB, DOCX, Final Draft, Fountain, HTML, Markdown and text"), tr("A JSON command API and an MCP server under the desktop UI")].map((t) => <li key={t}>{t}</li>)}
        </ul>
        <p>{supportSentence(say)}</p>
        <button type="button" onClick={() => ref.current?.close()}>{tr("Close")}</button>
        </>}
      </dialog>
    </>
  );
}
