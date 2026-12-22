import { useState } from "react";
import { api, type ImportedComments, type ProjectInfo, type Returned, type ReturnedChange, type ReturnedProposal } from "../api";
import { pickFile, pickSavePath } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { encrypt, reply } from "../share/relay";
import { received } from "../share/store";
import { useUi } from "../state/ui";
import { Dialog } from "./Dialog";
import { changedMiddle, fileSlug } from "./share";
import css from "./Shell.module.css";
import { fromBase64 } from "../web/files";

/** What is left to show after "Open what someone sent back…". */
export type SentBack =
  | { kind: "missing"; missing: ImportedComments["missing"] }
  | { kind: "changes"; source: Returned; proposal: ReturnedProposal }
  | null;

/** Goes to a chapter, with its comments open. */
function show(document: string | undefined) {
  if (!document) return;
  const ui = useUi.getState();
  ui.select(document);
  ui.setView("write");
  ui.setChecksOpen(false);
  ui.setCommentsOpen(true);
}

const newComments = (count: number, reader: string) => (count === 0
  ? trf("Nothing new from {reader}.", { reader })
  : trf("{count} new comments from {reader}", { count, reader }));

/**
 * *File > Open what someone sent back…*: a reader's comments are added at once; an
 * edited copy is listed for the writer to choose from.
 */
export async function openSentBack(): Promise<SentBack> {
  const say = useUi.getState().say;
  const path = await pickFile(tr("Open what someone sent back"));
  if (!path) return null;
  try {
    return await bringHome({ path }, /\.zip$/i.test(path));
  } catch (e) {
    say((e as Error).message, true);
    return null;
  }
}

/** A comments file, or an edited copy, from wherever it came. Throws what went wrong. */
export async function bringHome(source: Returned, edited: boolean): Promise<SentBack> {
  const say = useUi.getState().say;
  if (edited) {
    const proposal = await api.reviewChanges(source);
    if (proposal.changes.length > 0) return { kind: "changes", source, proposal };
    // No edits to choose between: just bring in what they said.
    const done = await api.reviewApply({ ...source, accept: [], revision: proposal.revision });
    say(newComments(done.comments, done.reader));
    return null;
  }
  const done = await api.reviewImport(source);
  say(done.warning === "tracked"
    ? tr("Comments added. That file also has tracked changes, which were not brought in.")
    : newComments(done.added + done.updated, done.reader));
  show(done.documents[0]);
  return done.missing.length > 0 ? { kind: "missing", missing: done.missing } : null;
}

/** *Send comments back* / *Send changes back*, from a copy someone sent. */
/** True once it has been sent or saved. */
export async function sendBack(info: ProjectInfo): Promise<boolean> {
  const review = info.review;
  if (!review) return false;
  const say = useUi.getState().say;
  // "Your name" is what a new project is called before the author writes theirs.
  const author = info.author.trim() === "Your name" ? "" : info.author.trim();
  // A copy that came by link goes back the same way, with nothing to save or attach.
  const link = received(review.id);
  if (link) {
    try {
      const bytes = fromBase64((await api.reviewReturnData()).data);
      await reply(link.server, link.id, await encrypt(link.key, "reply", bytes));
      say(author ? trf("Sent to {author}.", { author }) : tr("Sent to the author."));
      return true;
    } catch (e) {
      // Fall through to saving a file, so their work can still get home.
      say((e as Error).message, true);
    }
  }
  const name = `${fileSlug(info.title || tr("Untitled"))}-${review.can_edit ? "changes" : "comments"}-from-${fileSlug(review.reader)}${review.can_edit ? ".portmanteau.zip" : ".json"}`;
  try {
    const path = await pickSavePath(review.can_edit ? tr("Save your changes") : tr("Save your comments"), name);
    if (!path) return false;
    await api.reviewReturn({ path });
    say(author
      ? trf("Saved. Now email that file to {author}.", { author })
      : tr("Saved. Now email that file to the author."));
    return true;
  } catch (e) {
    say((e as Error).message, true);
    return false;
  }
}

/** Shown once when a copy that may be edited is opened: what it is and what to do. */
export function CopyWelcome({ info, onClose }: { info: ProjectInfo; onClose: () => void }) {
  return (
    <Dialog title={tr("A copy for you to work on")} help="reader" onClose={onClose}>
      {info.review?.message && <p className={css.reviewMessage}>{info.review.message}</p>}
      <p>{tr("Change anything you like and add comments. When you are done, choose Send changes back.")}</p>
      <div className={css.buttons}>
        <button type="button" className={css.primary} onClick={onClose}>{tr("Start")}</button>
      </div>
    </Dialog>
  );
}

/** Comments whose chapter has since been deleted, shown so that nothing is lost unseen. */
export function MissingComments({ missing, onClose }: { missing: ImportedComments["missing"]; onClose: () => void }) {
  return (
    <Dialog title={tr("Comments on chapters you no longer have")} help="back" onClose={onClose}>
      <ul className={css.missing}>
        {missing.map((m, i) => (
          <li key={i}>
            <strong>{m.title || tr("Untitled")}</strong>
            <em>“{m.quote}”</em>
            <span>{m.text}</span>
          </li>
        ))}
      </ul>
      <div className={css.buttons}>
        <button type="button" className={css.primary} onClick={onClose}>{tr("Close")}</button>
      </div>
    </Dialog>
  );
}

function what(change: ReturnedChange): string {
  switch (change.kind) {
    case "text": return tr("Text");
    case "new": return tr("New chapter");
    case "delete": return tr("They removed this");
    case "restore": return tr("You deleted this, but they worked on it");
    case "move": return tr("Moved to another folder");
    case "order": return tr("Chapter order");
    case "item": return tr("Database entry");
    case "item_new": return tr("New database entry");
    case "item_delete": return tr("They removed this database entry");
    default: return ({
      attachments: tr("Attached files"), title: tr("Title"), synopsis: tr("Synopsis"), notes: tr("Notes"), label: tr("Label"), status: tr("Status"),
      include_in_export: tr("Include in compile"), show_title: tr("Show title"), list_in_contents: tr("List in contents"), word_target: tr("Word target"),
    } as Record<string, string>)[change.field] ?? change.field;
  }
}

/** One version of a passage, with the part that differs marked. */
function Version({ label, parts, mark }: { label: string; parts: [string, string, string]; mark: string }) {
  return (
    <div className={css.version}>
      <span className={css.factLabel}>{label}</span>
      <p>{parts[0]}{parts[1] && <mark className={mark}>{parts[1]}</mark>}{parts[2]}</p>
    </div>
  );
}

/** Their edits, one by one. Ticked ones are applied; a change both made starts unticked. */
export function ChangesDialog({ source, proposal, onClose }: { source: Returned; proposal: ReturnedProposal; onClose: () => void }) {
  const [chosen, setChosen] = useState(() => new Set(proposal.changes.filter((c) => !c.conflict).map((c) => c.id)));
  const [busy, setBusy] = useState(false);
  const say = useUi((s) => s.say);
  const toggle = (id: string, on: boolean) => {
    const next = new Set(chosen);
    if (on) next.add(id); else next.delete(id);
    setChosen(next);
  };
  const apply = async () => {
    setBusy(true);
    try {
      const done = await api.reviewApply({ ...source, accept: [...chosen], revision: proposal.revision });
      say(trf("Applied {count} changes from {reader}", { count: done.accepted, reader: done.reader }));
      onClose();
    } catch (e) {
      say((e as Error).message, true);
      setBusy(false);
    }
  };
  return (
    <Dialog title={trf("Changes from {reader}", { reader: proposal.reader })} help="back" onClose={onClose}>
      <div className={css.changes}>
        <p className={css.muted}>{tr("Ticked changes are applied. The rest are set aside. A checkpoint is saved first, so you can always go back.")}</p>
        <div className={css.buttons}>
          <button type="button" onClick={() => setChosen(new Set(proposal.changes.map((c) => c.id)))}>{tr("Tick all")}</button>
          <button type="button" onClick={() => setChosen(new Set())}>{tr("Untick all")}</button>
        </div>
        <ul>
          {proposal.changes.map((change) => {
            const [before, after] = changedMiddle(change.before, change.after);
            return (
              <li key={change.id} data-conflict={change.conflict || undefined}>
                <label>
                  <input type="checkbox" checked={chosen.has(change.id)} onChange={(e) => toggle(change.id, e.target.checked)} />
                  <strong>{change.title || tr("Untitled")}</strong>
                  <span className={css.muted}>{what(change)}</span>
                </label>
                {change.conflict && <p className={css.conflict}>{tr("This clashes with your version. Tick to use theirs; leave it unticked to keep yours.")}</p>}
                {change.formatting && <p className={css.muted}>{tr("Only the formatting is different.")}</p>}
                {change.before && <Version label={tr("Yours")} parts={before} mark={css.removed} />}
                {change.after && <Version label={tr("Theirs")} parts={after} mark={css.added} />}
              </li>
            );
          })}
        </ul>
        {proposal.comments > 0 && <p className={css.muted}>{trf("{count} new comments will be added too.", { count: proposal.comments })}</p>}
        <div className={css.buttons}>
          <button type="button" onClick={onClose}>{tr("Not now")}</button>
          <button type="button" className={css.primary} disabled={busy} onClick={() => void apply()}>{tr("Apply ticked changes")}</button>
        </div>
      </div>
    </Dialog>
  );
}
