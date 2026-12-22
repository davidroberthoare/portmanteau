import { useEditorState, type Editor } from "@tiptap/react";
import { useEffect, useRef, useState } from "react";
import { api, type CommentRow } from "../api";
import { confirm } from "../api/dialogs";
import { tr, trf } from "../i18n";
import { useUi } from "../state/ui";
import { commentIdsAt, commentRange, markComment, unmarkComment } from "./comments";
import { pmPosToDocChar } from "./positions";
import css from "./editor.module.css";

/** A passage as one short line: no picture or footnote markers. */
const quoted = (text: string) => {
  const clean = text.replace(/[\uE000\uFFFC]/g, "").replace(/[\n\u2028]+/g, " ");
  return clean.length > 60 ? `${clean.slice(0, 60)}…` : clean;
};

const who = (author: string) => author || tr("You");

/** A box for writing: Ctrl/Cmd+Enter saves, Escape leaves. */
function Compose({ label, initial = "", save, cancel }: { label: string; initial?: string; save: (text: string) => Promise<void>; cancel: () => void }) {
  const [text, setText] = useState(initial);
  const [busy, setBusy] = useState(false);
  const send = () => {
    if (busy || !text.trim()) return;
    setBusy(true);
    void save(text).finally(() => setBusy(false));
  };
  return (
    <div className={css.compose}>
      <textarea
        rows={3}
        autoFocus
        value={text}
        aria-label={label}
        placeholder={tr("Write a comment…")}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); send(); }
          else if (e.key === "Escape") { e.preventDefault(); cancel(); }
        }}
      />
      <div className={css.commentActions}>
        <button type="button" className={css.linkButton} onClick={cancel}>{tr("Cancel")}</button>
        <button type="button" className={css.linkButton} disabled={busy || !text.trim()} onClick={send}>{tr("Save")}</button>
      </div>
    </div>
  );
}

/**
 * The side panel of comments: who said what about which passage. `flush` saves what is typed, so the
 * core sees the same text the editor does; `reload` re-reads the list.
 */
export function CommentsPanel({ editor, docId, comments, reload, flush, fixed }: {
  editor: Editor;
  docId: string;
  comments: CommentRow[];
  reload: () => Promise<void>;
  flush: () => Promise<void>;
  /** Always open (the reader's view), so it has no close button. */
  fixed?: boolean;
}) {
  const close = useUi((s) => s.setCommentsOpen);
  const draft = useUi((s) => (s.commentDraft?.docId === docId ? s.commentDraft : null));
  const setDraft = useUi((s) => s.setCommentDraft);
  const focused = useUi((s) => s.commentFocus);
  const setFocused = useUi((s) => s.setCommentFocus);
  // The entry to mark: the one asked for, until the caret moves into other commented text.
  const [current, setCurrent] = useState<string | null>(null);
  const atCaret = useEditorState({ editor, selector: ({ editor: e }) => commentIdsAt(e.state.doc, e.state.selection.from)[0] ?? null });
  useEffect(() => { if (atCaret) setCurrent(atCaret); }, [atCaret]);
  const say = useUi((s) => s.say);
  const [showResolved, setShowResolved] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const [replying, setReplying] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  // Where the unsaved comment goes moves with the text typed around it.
  const target = useRef(draft);
  target.current = draft;
  useEffect(() => {
    const map = ({ transaction }: { transaction: { docChanged: boolean; mapping: { map: (pos: number, assoc?: number) => number } } }) => {
      const at = target.current;
      if (!at || !transaction.docChanged) return;
      const next = { docId: at.docId, from: transaction.mapping.map(at.from, 1), to: transaction.mapping.map(at.to, -1) };
      target.current = next;
      setDraft(next);
    };
    editor.on("transaction", map);
    return () => void editor.off("transaction", map);
  }, [editor, setDraft]);
  useEffect(() => {
    if (!focused) return;
    if (comments.find((c) => c.id === focused)?.resolved) setShowResolved(true);
    const entry = list.current?.querySelector<HTMLElement>(`[data-id="${CSS.escape(focused)}"]`);
    if (!entry) return; // the list or the resolved ones are not shown yet
    setCurrent(focused);
    entry.scrollIntoView({ block: "nearest" });
    entry.focus();
    setFocused(null); // once: a later reload must not pull the keyboard back here
  }, [focused, comments, showResolved, setFocused]);

  const run = async (work: () => Promise<unknown>) => {
    try {
      await work();
      await reload();
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  const add = (text: string) => run(async () => {
    await flush();
    const at = target.current;
    if (!at) return;
    const made = await api.commentAdd({ id: docId, start: pmPosToDocChar(editor.state.doc, at.from), end: pmPosToDocChar(editor.state.doc, at.to), text });
    // Typing while the command ran has moved the target.
    const now = target.current ?? at;
    markComment(editor, now.from, now.to, made.id);
    setDraft(null);
  });
  const remove = async (c: CommentRow) => {
    if (!(await confirm(tr("Delete this comment?"), tr("Delete"), tr("Cancel"), tr("Delete")))) return;
    await run(async () => {
      await api.commentDelete({ id: docId, comment: c.id });
      unmarkComment(editor, c.id);
    });
  };
  const go = (c: CommentRow) => {
    const range = commentRange(editor.state.doc, c.id);
    if (range) editor.chain().focus().setTextSelection(range).scrollIntoView().run();
  };

  const shown = comments.filter((c) => showResolved || !c.resolved);
  const placed = shown.filter((c) => c.attached);
  const lost = shown.filter((c) => !c.attached);
  const resolvedCount = comments.filter((c) => c.resolved).length;

  const entry = (c: CommentRow) => (
    <li key={c.id} data-id={c.id} tabIndex={-1} data-current={current === c.id || undefined} data-resolved={c.resolved || undefined}>
      {c.attached ? (
        <button type="button" className={css.commentQuote} onClick={() => go(c)} title={tr("Show in the text")}>“{quoted(c.passage ?? c.quote)}”</button>
      ) : (
        <span className={css.commentQuote}>“{quoted(c.quote)}”</span>
      )}
      <span className={css.commentHead}><strong>{who(c.author)}</strong> <span>{c.created}</span></span>
      {editing === c.id ? (
        <Compose label={tr("Edit comment")} initial={c.text} cancel={() => setEditing(null)} save={(text) => run(async () => { await api.commentUpdate({ id: docId, comment: c.id, text }); setEditing(null); })} />
      ) : (
        <p className={css.commentText}>{c.text}</p>
      )}
      {c.replies.map((r) => (
        <div key={r.id} className={css.commentReply}>
          <span className={css.commentHead}><strong>{who(r.author)}</strong> <span>{r.created}</span></span>
          <p className={css.commentText}>{r.text}</p>
        </div>
      ))}
      {replying === c.id && (
        <Compose label={tr("Reply")} cancel={() => setReplying(null)} save={(text) => run(async () => { await api.commentReply({ id: docId, comment: c.id, text }); setReplying(null); })} />
      )}
      <div className={css.commentActions}>
        <button type="button" className={css.linkButton} onClick={() => setReplying(c.id)}>{tr("Reply")}</button>
        {c.can_resolve && <button type="button" className={css.linkButton} onClick={() => void run(() => api.commentUpdate({ id: docId, comment: c.id, resolved: !c.resolved }))}>{c.resolved ? tr("Reopen") : tr("Resolve")}</button>}
        {c.can_change && c.author === "" && <button type="button" className={css.linkButton} onClick={() => setEditing(c.id)}>{tr("Edit")}</button>}
        {c.can_change && <button type="button" className={css.linkButton} onClick={() => void remove(c)}>{tr("Delete")}</button>}
      </div>
    </li>
  );

  return (
    <aside className={css.checksPanel} aria-label={tr("Comments")}>
      <div className={css.checksHead}>
        <strong>{tr("Comments")}</strong>
        {!fixed && <button type="button" className={css.tool} aria-label={tr("Close")} title={tr("Close")} onClick={() => close(false)}>×</button>}
      </div>
      <p className={css.hint} style={{ margin: 0 }}>{tr("Comments are never printed.")}</p>
      {resolvedCount > 0 && (
        <label className={css.hint}>
          <input type="checkbox" checked={showResolved} onChange={(e) => setShowResolved(e.target.checked)} /> {trf("Show resolved ({count})", { count: resolvedCount })}
        </label>
      )}
      <div className={css.commentScroll} ref={list}>
        {draft && (
          <div className={css.commentDraft}>
            <span className={css.commentQuote}>“{quoted(editor.state.doc.textBetween(draft.from, draft.to, " "))}”</span>
            <Compose label={tr("New comment")} cancel={() => setDraft(null)} save={add} />
          </div>
        )}
        {!draft && comments.length === 0 && <p className={css.hint}>{tr("No comments yet. Select some text and choose Comment.")}</p>}
        <ul className={css.commentList}>{placed.map(entry)}</ul>
        {lost.length > 0 && (
          <>
            <h3 className={css.commentHeading}>{tr("Passage changed")}</h3>
            <ul className={css.commentList}>{lost.map(entry)}</ul>
          </>
        )}
      </div>
    </aside>
  );
}
