import { useEffect, useState } from "react";
import { confirm } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { fetchReply, decrypt, replies, shareLink, stop } from "../share/relay";
import { markSeen, removeSent, sentLinks, type Sent } from "../share/store";
import { sendLatest } from "../share/exchange";
import { UploadProgress } from "./UploadProgress";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";
import { bringHome, type SentBack } from "./SentBack";
import css from "./Shell.module.css";
import { toBase64 } from "../web/files";

export async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    useUi.getState().say(tr("Link copied"));
  } catch {
    useUi.getState().say(tr("Select the link and copy it"), true);
  }
}

/** The newest reply to a link, fetched, decrypted and opened like a file that came back. */
export async function openReply(link: Sent, n: number): Promise<SentBack> {
  try {
    const bytes = await decrypt(link.key, "reply", await fetchReply(link.server, link.id, link.token, n));
    // A zip is an edited copy; anything else is a comments file.
    const edited = bytes[0] === 0x50 && bytes[1] === 0x4b;
    const result = await bringHome({ data: toBase64(bytes) }, edited);
    markSeen(link.id, n);
    return result;
  } catch (e) {
    useUi.getState().say((e as Error).message, true);
    return null;
  }
}

/** The newest reply to each link of this project that has not been opened yet. */
export async function newReplies(project: string): Promise<{ link: Sent; n: number }[]> {
  const found = await Promise.all(sentLinks(project).map(async (link) => {
    const list = await replies(link.server, link.id, link.token).catch(() => []);
    const n = list.length ? list[list.length - 1].n : 0;
    return n > link.seen ? { link, n } : null;
  }));
  return found.filter((f) => f !== null);
}

/** *File > Shared links…*: what is out there, what has come back, and a way to stop. */
export function SharedLinks({ project, documents, onSent, onClose, onResult }: { project: string; documents: Set<string>; onSent: () => Promise<unknown>; onClose: () => void; onResult: (result: SentBack) => void }) {
  const [links, setLinks] = useState(() => sentLinks(project));
  // Per link: the newest reply's number, 0 for none, or why it could not be asked.
  const [state, setState] = useState<Record<string, number | string>>({});
  const say = useUi((s) => s.say);
  useEffect(() => {
    for (const link of links) {
      void replies(link.server, link.id, link.token).then(
        (list) => setState((s) => ({ ...s, [link.id]: list.length ? list[list.length - 1].n : 0 })),
        (e: Error) => setState((s) => ({ ...s, [link.id]: e.message })),
      );
    }
  }, [links]);
  const [busy, setBusy] = useState(false);
  const [sending, setSending] = useState<{ id: string; value: number } | null>(null);
  const latest = async (link: Sent) => {
    setBusy(true);
    setSending({ id: link.id, value: -1 });
    try {
      await sendLatest(link, documents, (value) => setSending({ id: link.id, value }));
      await onSent();
      say(trf("{reader}'s link now has the latest version.", { reader: link.reader }));
    } catch (e) {
      say((e as Error).message, true);
    } finally {
      setBusy(false);
      setSending(null);
    }
  };
  const end = async (link: Sent) => {
    if (!(await confirm(trf("Stop sharing with {reader}? Their link will stop working, and anything they sent that you have not opened is lost.", { reader: link.reader }), tr("Stop sharing"), tr("Cancel"), tr("Stop sharing")))) return;
    try {
      await stop(link.server, link.id, link.token);
    } catch (e) {
      say((e as Error).message, true);
      return;
    }
    removeSent(link.id);
    setLinks(sentLinks(project));
  };
  return (
    <Dialog title={tr("Shared links")} help="links" onClose={onClose}>
      <div className={css.changes}>
        {links.length === 0 && <p>{tr("Nothing is shared by link from this project.")}</p>}
        <ul>
          {links.map((link) => {
            const n = state[link.id];
            return (
              <li key={link.id}>
                <strong>{link.reader}</strong>{" "}
                <span className={css.muted}>{link.canEdit ? tr("can edit") : tr("can comment")} · {trf("until {date}", { date: new Date(link.expires * 1000).toLocaleDateString() })}</span>
                <p className={css.muted}>
                  {typeof n === "string" ? n : n === undefined ? tr("Checking…") : n === 0 ? tr("Nothing sent back yet") : n > link.seen ? tr("Something new has come back") : tr("You have opened what they sent")}
                </p>
                {sending?.id === link.id && <UploadProgress value={sending.value} />}
                <div className={css.buttons}>
                  <button type="button" onClick={() => void end(link)}>{tr("Stop sharing")}</button>
                  {/* Not while something of theirs is waiting: the new version would not have it. */}
                  <button type="button" disabled={busy || typeof n !== "number" || n > link.seen} title={tr("Open what they sent first, if anything is waiting")} onClick={() => void latest(link)}>{tr("Send the latest version")}</button>
                  <button type="button" onClick={() => void copyText(shareLink(link.server, link.id, link.key))}>{tr("Copy link")}</button>
                  {typeof n === "number" && n > 0 && <button type="button" className={css.primary} onClick={() => void openReply(link, n).then((r) => { onResult(r); onClose(); })}>{tr("Open what they sent")}</button>}
                </div>
              </li>
            );
          })}
        </ul>
        <div className={css.buttons}>
          <button type="button" onClick={onClose}>{tr("Close")}</button>
        </div>
      </div>
    </Dialog>
  );
}
