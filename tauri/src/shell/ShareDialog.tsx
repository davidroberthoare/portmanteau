import { useMemo, useState } from "react";
import { api, type DocumentRow } from "../api";
import { pickSavePath } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useHelp } from "../state/help";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";
import css from "./Shell.module.css";
import { UploadProgress } from "./UploadProgress";
import { fileSlug, shareableRows } from "./share";
import { create, encrypt, newKey, ping, serverAddress, shareLink, type Server } from "../share/relay";
import { addSent, server as savedServer, setServer } from "../share/store";
import { fromBase64 } from "../web/files";
import { copyText } from "./SharedLinks";

/**
 * *File > Share with someone…*: who it is for and which chapters. The file it writes
 * holds only those chapters' text; the core decides what goes in (`review.create`).
 */
export function ShareDialog({ rows, title, project, readers, onShared, onClose }: { rows: DocumentRow[]; title: string; project: string; readers: string[]; onShared: () => void; onClose: () => void }) {
  const list = useMemo(() => shareableRows(rows), [rows]);
  const [reader, setReader] = useState("");
  const [message, setMessage] = useState("");
  const [chosen, setChosen] = useState(() => new Set(list.filter((r) => r.inDraft && r.row.kind !== "Folder" && r.row.include_in_export).map((r) => r.row.id)));
  const [busy, setBusy] = useState(false);
  const [canEdit, setCanEdit] = useState(false);
  const [whole, setWhole] = useState(false);
  const everything = canEdit && whole;
  const [ownComments, setOwnComments] = useState(false);
  const [attachments, setAttachments] = useState(true);
  // How far a link upload has got; null when none is under way.
  const [progress, setProgress] = useState<number | null>(null);
  // Someone shared with before: their conversations go back to them.
  const returning = readers.find((r) => r.toLowerCase() === reader.trim().toLowerCase());
  const [byLink, setByLink] = useState(false);
  const [days, setDays] = useState(30);
  const known = useMemo(savedServer, []);
  const [address, setAddress] = useState(known?.url ?? "");
  const [key, setKey] = useState(known?.key ?? "");
  const [changingServer, setChangingServer] = useState(!known);
  const [link, setLink] = useState("");
  const say = useUi((s) => s.say);
  const showHelp = useHelp((s) => s.show);

  const toggle = (ids: string[], on: boolean) => {
    const next = new Set(chosen);
    for (const id of ids) if (on) next.add(id); else next.delete(id);
    setChosen(next);
  };
  /** Puts an encrypted copy on the writer's sharing server and shows the link to it. */
  const makeLink = async (what: Parameters<typeof api.reviewShareData>[0]) => {
    const url = serverAddress(address);
    if (!url) throw new Error(tr("Enter the server's address, starting with https://"));
    const server: Server = { url, key: key.trim() };
    await ping(server); // before anything is made, so a typing mistake costs nothing
    setServer(server);
    setProgress(-1);
    const made = await api.reviewShareData(what);
    const secret = newKey();
    const stored = await create(server, days, await encrypt(secret, "share", fromBase64(made.data)), setProgress);
    addSent({ project, reader: what.reader.trim(), canEdit, server: url, id: stored.id, key: secret, token: stored.token, expires: stored.expires, seen: 0, what: { documents: everything ? [] : [...chosen], whole: everything, message, own_comments: ownComments, attachments } });
    setLink(shareLink(url, stored.id, secret));
    onShared();
  };
  const share = async () => {
    setBusy(true);
    try {
      const what = { reader, message, documents: everything ? [] : [...chosen], can_edit: canEdit, whole: everything, own_comments: ownComments, attachments };
      if (byLink) return await makeLink(what);
      const start = `${fileSlug(title || tr("Untitled"))}-for-${fileSlug(reader)}.portmanteau.zip`;
      const path = await pickSavePath(tr("Save the copy to send"), start);
      if (!path) return;
      await api.reviewCreate({ ...what, path });
      onShared();
      say(trf("Saved. Now send that file to {reader}.", { reader: reader.trim() }));
      onClose();
    } catch (e) {
      say((e as Error).message, true);
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  if (link) {
    return (
      <Dialog title={trf("Link for {reader}", { reader: reader.trim() })} help="links" onClose={onClose}>
        <div className={css.form}>
          <p>{tr("Send them this link. Anyone who has it can open the copy, so send it privately.")}</p>
          <input readOnly value={link} aria-label={tr("Link")} onFocus={(e) => e.target.select()} />
          <p className={css.muted}>{tr("What they send back is under File > Shared links.")}</p>
          <div className={css.buttons}>
            <button type="button" onClick={onClose}>{tr("Close")}</button>
            <button type="button" className={css.primary} onClick={() => void copyText(link)}>{tr("Copy link")}</button>
          </div>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog title={tr("Share with someone")} help="send" onClose={onClose}>
      <form className={css.form} onSubmit={(e) => { e.preventDefault(); void share(); }}>
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Their name")}</span>
          <input autoFocus value={reader} maxLength={200} list="pm-readers" onChange={(e) => setReader(e.target.value)} />
          <datalist id="pm-readers">{readers.map((r) => <option key={r} value={r} />)}</datalist>
        </label>
        {returning !== undefined && <p className={css.muted}>{trf("{reader}’s earlier comments, and your replies to them, go with this copy.", { reader: returning })}</p>}
        <fieldset className={css.choice}>
          <legend className={css.factLabel}>{tr("What can they do?")}</legend>
          <label><input type="radio" name="can" checked={!canEdit} onChange={() => setCanEdit(false)} /><span>{tr("Read and comment")}</span></label>
          <label><input type="radio" name="can" checked={canEdit} onChange={() => setCanEdit(true)} /><span>{tr("Edit (you choose which changes to keep)")}</span></label>
        </fieldset>
        {canEdit && (
          <fieldset className={css.choice}>
            <legend className={css.factLabel}>{tr("What do they get?")}</legend>
            <label><input type="radio" name="what" checked={!whole} onChange={() => setWhole(false)} /><span>{tr("Just the text of the chapters")}</span></label>
            <label><input type="radio" name="what" checked={whole} onChange={() => setWhole(true)} /><span>{tr("The whole project")}</span></label>
          </fieldset>
        )}
        {!everything && <fieldset className={css.shareList}>
          <legend className={css.factLabel}>{tr("Chapters to share")}</legend>
          {list.map(({ row, depth, texts }) => {
            const all = texts.length > 0 && texts.every((id) => chosen.has(id));
            const some = texts.some((id) => chosen.has(id));
            return (
              <label key={row.id} style={{ paddingLeft: depth * 16 }}>
                <input
                  type="checkbox"
                  checked={all}
                  disabled={texts.length === 0}
                  ref={(box) => { if (box) box.indeterminate = some && !all; }}
                  onChange={(e) => toggle(texts, e.target.checked)}
                />
                <span>{row.title || tr("Untitled")}</span>
              </label>
            );
          })}
        </fieldset>}
        <label className={css.field}>
          <span className={css.factLabel}>{tr("Message (optional)")}</span>
          <textarea rows={3} value={message} maxLength={5000} onChange={(e) => setMessage(e.target.value)} />
        </label>
        {!everything && (
          <label className={css.checkLine}><input type="checkbox" checked={ownComments} onChange={(e) => setOwnComments(e.target.checked)} /><span>{tr("Include my own comments")}</span></label>
        )}
        {everything && (
          <label className={css.checkLine}><input type="checkbox" checked={attachments} onChange={(e) => setAttachments(e.target.checked)} /><span>{tr("Include research attachments")}</span></label>
        )}
        <p className={css.muted}>{everything
          ? tr("They get your chapters, notes, research, characters and comments. Your history and statistics are not included.")
          : tr("Your notes, synopses, research, characters and history are not included, and nobody else’s comments are.")}</p>
        <fieldset className={css.choice}>
          <legend className={css.factLabel}>{tr("How will you send it?")}</legend>
          <label><input type="radio" name="how" checked={!byLink} onChange={() => setByLink(false)} /><span>{tr("As a file")}</span></label>
          <label><input type="radio" name="how" checked={byLink} onChange={() => setByLink(true)} /><span>{tr("As a link")}</span></label>
        </fieldset>
        {byLink && canEdit && <p className={css.muted}>{tr("While the link lasts, you each see which chapter the other is on.")}</p>}
        {byLink && changingServer && (
          <>
            <p className={css.muted}>{tr("Links need your own sharing server, set up once.")}</p>
            <button type="button" className={css.linkButtonLeft} onClick={() => showHelp("server")}>{tr("How to set one up")}</button>
            <label className={css.field}>
              <span className={css.factLabel}>{tr("Server address")}</span>
              <input value={address} placeholder="https://example.com/share/" onChange={(e) => setAddress(e.target.value)} />
            </label>
            <label className={css.field}>
              <span className={css.factLabel}>{tr("Server key")}</span>
              <input type="password" value={key} onChange={(e) => setKey(e.target.value)} />
            </label>
          </>
        )}
        {byLink && (
          <label className={css.field}>
            <span className={css.factLabel}>{tr("The link works for")}</span>
            <select value={days} onChange={(e) => setDays(Number(e.target.value))}>
              {[7, 30, 90].map((n) => <option key={n} value={n}>{trf("{n} days", { n })}</option>)}
            </select>
          </label>
        )}
        {byLink && !changingServer && <button type="button" className={css.linkButtonLeft} onClick={() => setChangingServer(true)}>{tr("Change server…")}</button>}
        {progress !== null && <UploadProgress value={progress} />}
        <div className={css.buttons}>
          <button type="button" onClick={onClose}>{tr("Cancel")}</button>
          <button type="submit" className={css.primary} disabled={busy || !reader.trim() || (!everything && chosen.size === 0) || (byLink && !address.trim())}>{byLink ? tr("Make the link") : tr("Save the file…")}</button>
        </div>
      </form>
    </Dialog>
  );
}
