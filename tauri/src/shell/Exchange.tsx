import { useEffect, useState } from "react";
import type { DocumentRow, ProjectInfo } from "../api";
import { tr, trf } from "../i18n";
import { fetchCopy, leaveNote, newerThan, readNote, rememberOpened, type Channel, type Link, type Note } from "../share/exchange";
import { parseLink } from "../share/relay";
import { received, sentLinks } from "../share/store";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";
import type { projectActions } from "./projectActions";
import css from "./Shell.module.css";

type Actions = ReturnType<typeof projectActions>;

/** Fetches the copy behind a link and opens it (asking for a folder on the desktop). */
async function openCopy(link: Link, actions: Actions) {
  try {
    const copy = await fetchCopy(link);
    if (await actions.openCopy(copy.data)) await rememberOpened(link, copy.version);
  } catch (e) {
    useUi.getState().say((e as Error).message, true);
  }
}

/** *File > Open a shared link…*: for someone who works in the app and was sent a link. */
export function OpenLinkDialog({ actions, onClose }: { actions: Actions; onClose: () => void }) {
  const [text, setText] = useState("");
  const link = parseLink(text);
  return (
    <Dialog title={tr("Open a shared link")} help="reader" onClose={onClose}>
      <form className={css.form} onSubmit={(e) => { e.preventDefault(); if (link) { onClose(); void openCopy(link, actions); } }}>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Paste the link you were sent")}</span>
          <input autoFocus value={text} onChange={(e) => setText(e.target.value)} />
        </label>
        <p className={css.muted}>{text && !link ? tr("That does not look like a whole sharing link.") : tr("Only open links from people you know.")}</p>
        <div className={css.buttons}>
          <button type="button" onClick={onClose}>{tr("Cancel")}</button>
          <button type="submit" className={css.primary} disabled={!link}>{tr("Open")}</button>
        </div>
      </form>
    </Dialog>
  );
}

/** In a copy that came by link: says when the author has put a newer one behind it. */
export function NewerVersion({ review, actions }: { review: string; actions: Actions }) {
  const [newer, setNewer] = useState(false);
  useEffect(() => {
    const look = () => void newerThan(review).then(setNewer);
    setNewer(false);
    look();
    window.addEventListener("pm-link-opened", look);
    return () => window.removeEventListener("pm-link-opened", look);
  }, [review]);
  const link = received(review);
  if (!newer || !link) return null;
  return (
    <Dialog title={tr("A newer version is ready")} help="links" onClose={() => setNewer(false)}>
      <p>{tr("It opens as a fresh copy and this one is kept. If you have changed or commented on this one, send that back first.")}</p>
      <div className={css.buttons}>
        <button type="button" onClick={() => setNewer(false)}>{tr("Not now")}</button>
        <button type="button" className={css.primary} onClick={() => { setNewer(false); void openCopy(link, actions); }}>{tr("Get the new version")}</button>
      </div>
    </Dialog>
  );
}

/** The editing links this project is one end of. */
function channels(info: ProjectInfo): Channel[] {
  if (info.review) {
    const link = info.review.can_edit ? received(info.review.id) : null;
    return link ? [{ ...link, who: "guest", token: "", name: info.review.reader, shared: null }] : [];
  }
  return sentLinks(info.id).filter((s) => s.canEdit).map((s) => ({
    server: s.server, id: s.id, key: s.key, who: "owner" as const, token: s.token,
    name: info.author.trim() && info.author !== "Your name" ? info.author.trim() : tr("The author"),
    shared: s.what.whole ? null : s.what.documents,
  }));
}

/** Notes older than this say nothing about now. */
const RECENT = 2 * 60 * 60;

/**
 * "Kim was on Chapter Two 5 minutes ago". It advises, never locks. Looks when the chapter
 * changes and every few minutes while the window is in front; silent when offline.
 */
export function WorkingOn({ info, rows }: { info: ProjectInfo; rows: DocumentRow[] }) {
  const selected = useUi((s) => s.selectedId);
  const [notes, setNotes] = useState<Note[]>([]);
  const review = info.review?.id;
  useEffect(() => {
    let live = true;
    const look = () => {
      if (document.visibilityState !== "visible") return;
      const list = channels(info);
      if (selected) for (const c of list) void leaveNote(c, selected).catch(() => {});
      void Promise.all(list.map((c) => readNote(c).catch(() => null))).then((found) => live && setNotes(found.filter((n) => n !== null)));
    };
    const soon = window.setTimeout(look, 2000);
    const often = window.setInterval(look, 3 * 60 * 1000);
    return () => {
      live = false;
      window.clearTimeout(soon);
      window.clearInterval(often);
    };
  }, [info.id, review, selected]);
  const now = Date.now() / 1000;
  return (
    <>
      {notes.filter((n) => now - n.at < RECENT).map((n, i) => {
        const chapter = rows.find((r) => r.id === n.doc);
        if (!chapter) return null;
        const minutes = Math.max(0, Math.round((now - n.at) / 60));
        const values = { name: n.name, chapter: chapter.title || tr("Untitled"), n: minutes };
        return (
          <span key={i} className={n.doc === selected ? css.workingHere : css.muted}>
            {minutes < 2 ? trf("{name} is on “{chapter}”", values) : trf("{name} was on “{chapter}” {n} minutes ago", values)}
          </span>
        );
      })}
    </>
  );
}
