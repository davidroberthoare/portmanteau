import { ActivityTracker } from "./activity";
import { Placeholder } from "@tiptap/extensions";
import { EditorContent, useEditor, type Editor } from "@tiptap/react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api, onProjectChanged } from "../api";
import type { Document, DocumentRow, StyleSheet } from "../api";
import { Peek, useNeighbours } from "./Neighbours";
import { tr, trf } from "../i18n";
import { useProject } from "../state/project";
import { useUi } from "../state/ui";
import { TextSelection } from "@tiptap/pm/state";
import { docCharToPmPos } from "./positions";
import { fromTipTap, toTipTap, type PmDoc } from "./convert";
import { extensions, HEADINGS } from "./schema";
import { replaceContent, stable } from "./sync";
import { ObjectBar } from "./ObjectBar";
import { pastePicture } from "./InsertImage";
import { openWebAddress } from "../api/dialogs";
import { CheckPopover, type Popup } from "./CheckPopover";
import { ContextMenu } from "./ContextMenu";
import { ChecksPanel } from "./ChecksPanel";
import { CommentsPanel } from "./CommentsPanel";
import { addComment, commentIdsAt, dropForeignComments, useComments } from "./comments";
import { checksKey, issueAt } from "./checks";
import { useChecks } from "./useChecks";
import { useSettings } from "../state/settings";
import { FindBar } from "./FindBar";
import { CuePopup } from "./CuePopup";
import { MentionPopup } from "./MentionPopup";
import css from "./editor.module.css";
import { cycleStyle, styleByNumber } from "./script";
import type { CueKeys } from "./schema";
import { setMainEditor } from "./active";
import { Toolbar } from "./Toolbar";
import { useAutosave } from "./useAutosave";

interface Loaded {
  doc: Document;
  sheet: StyleSheet;
  css: string;
}

/** Loads a document and its style sheet, then hands them to the editor. */
export function ProseEditor({ docId, side = false, rows, bare = false, readOnly = false }: { docId: string; side?: boolean; rows?: DocumentRow[]; bare?: boolean; readOnly?: boolean }) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setLoaded(null);
    setFailed(null);
    Promise.all([api.documentGet({ id: docId }), api.styleCss({ id: docId })]).then(
      ([doc, style]) => live && setLoaded({ doc, sheet: style.sheet, css: style.css }),
      (e: Error) => live && setFailed(e.message),
    );
    return () => {
      live = false;
    };
  }, [docId]);
  if (failed) return <p className={css.empty}>{failed}</p>;
  if (!loaded) return null;
  // Remounted per document, so each one starts with its own content and history.
  return <Surface key={docId} loaded={loaded} side={side} rows={rows} bare={bare} readOnly={readOnly} />;
}

function Surface({ loaded, side, rows, bare, readOnly }: { loaded: Loaded; side: boolean; rows?: DocumentRow[]; bare: boolean; readOnly: boolean }) {
  const { doc } = loaded;
  // A research note is not manuscript text: it gets a few plain styles instead of the project's sheet.
  const sheet = useMemo(
    () => (bare
      ? ({ ...loaded.sheet, default_style: "body", styles: [["body", tr("Body")], ["h1", tr("Heading 1")], ["h2", tr("Heading 2")], ["h3", tr("Heading 3")]].map(([id, name]) => ({ id, name, format: {}, semantic_kind: null, next_style: null })) } as unknown as StyleSheet)
      : loaded.sheet),
    [bare, loaded.sheet],
  );
  const say = useUi((s) => s.say);
  const lastSaved = useRef(stable(doc.content));
  const [title, setTitle] = useState(doc.title);
  const savedTitle = useRef(doc.title);
  const { comments, reload: reloadComments } = useComments(doc.id);
  const knownComments = useRef(new Set<string>());
  knownComments.current = new Set(comments.map((c) => c.id));
  useEffect(() => () => { if (useUi.getState().commentDraft?.docId === doc.id) useUi.getState().setCommentDraft(null); }, [doc.id]);
  const [zoom, setZoom] = useState(0.001); // set before the first paint, so the page never visibly shrinks
  const scroller = useRef<HTMLDivElement>(null);

  const autosave = useAutosave<ReturnType<typeof fromTipTap>>(async (content) => {
    const text = stable(content);
    if (text === lastSaved.current) return;
    try {
      await api.documentUpdate({ id: doc.id, content });
      lastSaved.current = text;
    } catch (e) {
      say((e as Error).message, true);
    }
  });

  const isScript = doc.medium === "Screenplay" || doc.medium === "StagePlay" || doc.medium === "TvScript";
  const cueKeys = useRef<CueKeys | null>(null);
  const [cast, setCast] = useState<string[]>([]);
  const loadCast = useCallback(() => {
    if (isScript) api.itemList({ kind: "Character" }).then((r) => setCast(r.items.map((i) => i.title).filter(Boolean)), () => {});
  }, [isScript]);
  useEffect(loadCast, [loadCast]);
  const addCharacter = useCallback(
    (name: string, notes?: string) => void api.itemAdd({ kind: "Character", title: name, ...(notes ? { notes } : {}) }).then(loadCast, (e: Error) => say(e.message, true)),
    [loadCast, say],
  );
  const splitRef = useRef<(index: number) => void>(() => {});
  const exts = useMemo(
    () => [
      ...extensions({
        headingSplit: side || bare ? undefined : (i) => splitRef.current(i),
        defaultStyle: sheet.default_style,
        nextStyle: (id) => sheet.styles.find((s) => s.id === id)?.next_style ?? undefined,
        script: isScript
          ? { cycle: (cur, dir) => cycleStyle(sheet, cur, dir), byNumber: (n) => styleByNumber(sheet, n), cue: () => cueKeys.current }
          : undefined,
      }),
      ...(side || bare ? [] : [Placeholder.configure({ placeholder: tr("Begin at the beginning…") })]),
    ],
    [sheet, isScript, side, bare],
  );
  const grammarOn = useUi((s) => s.grammar);
  const [language, setLanguage] = useState("");
  const [generation, setGeneration] = useState(0);
  const [find, setFind] = useState<{ replace: boolean } | null>(null);
  const [popup, setPopup] = useState<Popup | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const showPopup = useRef(setPopup);
  showPopup.current = setPopup;
  useEffect(() => void api.spellLanguage().then((r) => setLanguage(r.language), () => {}), []);
  // Writing activity for the statistics: typing and reading time, words added, edited and deleted.
  const activity = useMemo(() => new ActivityTracker(), []);
  const lastWords = useRef(0);
  const atEnd = useRef(false);
  const countTimer = useRef(0);
  const record = useCallback(() => {
    for (const b of activity.drain()) void api.statsRecord({ ...b, doc: doc.id }).catch(() => {});
  }, [activity, doc.id]);
  useEffect(() => {
    const act = () => activity.acted(Date.now());
    window.addEventListener("pointermove", act);
    window.addEventListener("wheel", act);
    window.addEventListener("keydown", act);
    const tick = setInterval(() => { if (document.hasFocus()) activity.tick(Date.now()); }, 1000);
    const send = setInterval(record, 30000);
    return () => {
      window.removeEventListener("pointermove", act);
      window.removeEventListener("wheel", act);
      window.removeEventListener("keydown", act);
      clearInterval(tick);
      clearInterval(send);
      record();
    };
  }, [activity, record]);
  // The Edit menu asks for the find bar (Find / Replace in this document).
  useEffect(() => {
    if (side) return;
    const on = (e: Event) => setFind({ replace: (e as CustomEvent<boolean>).detail });
    window.addEventListener("pm-find", on);
    return () => window.removeEventListener("pm-find", on);
  }, [side]);
  const editorRef = useRef<Editor | null>(null);
  const focus = useUi((s) => s.focus);
  const { prev, next } = useNeighbours(rows, doc.id);
  // The strip above the page: status, words (live) and pages (from the real layout, refreshed after a pause).
  const [wordsNow, setWordsNow] = useState<number | null>(null);
  const [pageCount, setPageCount] = useState<number | null>(null);
  useEffect(() => {
    if (side) return;
    const t = window.setTimeout(() => void api.documentList().then((rs) => setPageCount(rs.find((r) => r.id === doc.id)?.pages ?? null), () => {}), 1500);
    return () => window.clearTimeout(t);
  }, [wordsNow, doc.id, side]);
  const checksOpen = useUi((s) => s.checksOpen);
  const commentsOpen = useUi((s) => s.commentsOpen);
  const editor = useEditor({
    extensions: exts,
    content: toTipTap(doc.content),
    // A reader's copy: the text can be selected and commented on, never typed into.
    editable: !readOnly,
    editorProps: {
      // Ctrl/Cmd+click follows a link: a web address opens in the browser, `note:<id>` opens that document.
      handleClick: (view, pos, event) => {
        if (!(event.ctrlKey || event.metaKey)) {
          const issue = issueAt(checksKey.getState(view.state) ?? [], pos);
          if (issue) {
            const at = view.coordsAtPos(issue.from);
            showPopup.current({ issue, x: at.left, y: at.bottom + 4 });
          } else showPopup.current(null);
          return false;
        }
        const href = (event.target as HTMLElement).closest("a")?.getAttribute("href");
        if (!href) return false;
        const gone = () => say(tr("That link points to something that no longer exists."), true);
        if (href.startsWith("note:")) {
          const id = href.slice(5);
          void api.documentList().then((rows) => (rows.some((r) => r.id === id) ? useUi.getState().select(id) : gone()), gone);
        } else if (href.startsWith("item:")) {
          const id = href.slice(5);
          void api.itemGet({ id }).then(() => { useUi.getState().setItemToOpen(id); useUi.getState().setView("database"); }, gone);
        }
        else void openWebAddress(href).catch((e: Error) => say(e.message, true));
        return true;
      },
      // Double-clicking commented text opens the comments panel with that comment ready to edit.
      handleDoubleClick: (view, pos) => {
        const [id] = commentIdsAt(view.state.doc, pos);
        if (!id) return false;
        useUi.getState().setChecksOpen(false);
        useUi.getState().setCommentsOpen(true);
        useUi.getState().setCommentFocus(id);
        return false;
      },
      transformPasted: (slice) => dropForeignComments(slice, knownComments.current),
      // A picture on the clipboard is stored in the project and placed at the caret.
      handlePaste: (_view, event) => {
        const file = [...(event.clipboardData?.files ?? [])].find((f) => f.type === "image/png" || f.type === "image/jpeg");
        if (!file || !editorRef.current) return false;
        event.preventDefault();
        void pastePicture(editorRef.current, sheet, file).catch((e: Error) => say(e.message, true));
        return true;
      },
      attributes: { spellcheck: "false", "data-page": "true", "aria-label": doc.title || tr("Document text"), role: "textbox", "aria-multiline": "true", ...(readOnly ? { tabindex: "0", "aria-readonly": "true" } : {}) },
    },
    onUpdate: ({ editor: e }) => {
      if (readOnly) return; // only comment marks change, and the core stores those itself
      // Nothing here walks the document: the save builds its JSON when it runs, and the words are counted after a pause.
      autosave.change((() => { const d = e.state.doc; return () => fromTipTap(d.toJSON() as PmDoc); })());
      activity.key(Date.now());
      const { $head } = e.state.selection;
      atEnd.current = $head.parentOffset >= $head.parent.content.size;
      window.clearTimeout(countTimer.current);
      countTimer.current = window.setTimeout(() => {
        const words = countWords(e.getText());
        activity.words(Date.now(), words - lastWords.current, atEnd.current);
        lastWords.current = words;
        setWordsNow(words);
      }, 500);
    },
    onBlur: () => void autosave.flush(),
  });
  editorRef.current = editor;
  // Enter at the end of a scene or chapter heading: the heading and what follows move into a new document.
  splitRef.current = (index) => {
    if (useSettings.getState().settings?.split_on_heading === false) return;
    void (async () => {
      try {
        await autosave.flush();
        const { id } = await api.documentSplit({ id: doc.id, paragraph: index });
        useUi.getState().setCaretAt({ docId: id, paragraph: 1, offset: 0 });
        useUi.getState().select(id);
      } catch (e) {
        say((e as Error).message, true);
      }
    })();
  };
  // A document that began with a heading and no longer does: offer to join it to the one before it.
  const [headless, setHeadless] = useState<{ previous: string } | null>(null);
  const hadHeading = useRef(HEADINGS.has(doc.content.paragraphs[0]?.style_id ?? "") && Boolean(doc.content.paragraphs[0]?.content?.length));
  const keepApart = useRef(false);
  useEffect(() => {
    if (side || bare || !editor) return;
    let timer = 0;
    const check = () => {
      const first = editor.state.doc.firstChild;
      const heading = Boolean(first && HEADINGS.has(first.attrs.styleId as string) && first.textContent.trim());
      if (heading) { hadHeading.current = true; keepApart.current = false; setHeadless(null); return; }
      if (!hadHeading.current || keepApart.current) return;
      void api.documentList().then((list) => {
        const me = list.find((r) => r.id === doc.id);
        const before = list.filter((r) => r.parent === me?.parent);
        const prior = before[before.findIndex((r) => r.id === doc.id) - 1];
        setHeadless(me && prior && prior.kind !== "Folder" && prior.medium === me.medium ? { previous: prior.id } : null);
      }, () => {});
    };
    const later = () => { window.clearTimeout(timer); timer = window.setTimeout(check, 1200); };
    editor.on("update", later);
    return () => { window.clearTimeout(timer); editor.off("update", later); };
  }, [editor, side, bare, doc.id]);
  const merge = async () => {
    try {
      await autosave.flush();
      const done = await api.documentMerge({ id: doc.id });
      useUi.getState().setCaretAt({ docId: done.id, paragraph: done.paragraph, offset: 0 });
      useUi.getState().select(done.id);
    } catch (e) {
      say((e as Error).message, true);
    }
  };
  useEffect(() => {
    if (side) return;
    setMainEditor(editor);
    return () => setMainEditor(null);
  }, [editor, side]);

  // A search result asked for this document: select the match once the editor holds the text.
  const reveal = useUi((s) => s.reveal);
  useEffect(() => { if (editor) lastWords.current = countWords(editor.getText()); }, [editor]);
  const caretAt = useUi((s) => s.caretAt);
  useEffect(() => {
    if (side || !editor || !caretAt || caretAt.docId !== doc.id) return;
    const d = editor.state.doc;
    const index = Math.min(caretAt.paragraph, d.childCount - 1);
    let pos = 0;
    for (let i = 0; i < index; i++) pos += d.child(i).nodeSize;
    const at = pos + 1 + Math.min(caretAt.offset, d.child(index).content.size);
    editor.view.dispatch(editor.state.tr.setSelection(TextSelection.create(d, at)).scrollIntoView());
    editor.view.focus();
    useUi.getState().setCaretAt(null);
  }, [editor, caretAt, doc.id]);
  useEffect(() => {
    if (side || !editor || !reveal || reveal.docId !== doc.id) return;
    const from = docCharToPmPos(editor.state.doc, reveal.start);
    const to = docCharToPmPos(editor.state.doc, reveal.end);
    editor.view.dispatch(editor.state.tr.setSelection(TextSelection.create(editor.state.doc, from, to)).scrollIntoView());
    editor.view.focus();
    useUi.getState().setReveal(null);
  }, [editor, reveal, doc.id]);

  const spellingOn = useSettings((st) => st.settings?.spellcheck ?? true);
  useChecks(editor, {
    docId: doc.id,
    flush: autosave.flush,
    grammar: grammarOn && !readOnly,
    spelling: spellingOn && !readOnly,
    language,
    generation,
    grammarStyles: isScript ? ["action", "dialogue"] : undefined,
  });

  // Changes made elsewhere (an agent, search and replace, a restore) show up here too.
  useEffect(() => {
    const stop = onProjectChanged(({ revision }) => {
      const foreign = useProject.getState().sawEvent(revision);
      if (!foreign || autosave.pending() || !editor) return;
      void api.documentGet({ id: doc.id }).then((fresh) => {
        const text = stable(fresh.content);
        if (text === lastSaved.current || autosave.pending()) return;
        lastSaved.current = text;
        const top = scroller.current?.scrollTop;
        replaceContent(editor, fresh.content);
        if (scroller.current && top !== undefined) scroller.current.scrollTop = top;
      }, () => {});
    });
    return () => void stop.then((f) => f());
  }, [editor, doc.id, autosave]);

  // The page is as wide as the paper; shrink it to fit a narrow window.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const fit = () => setZoom(bare ? 1 : Math.max(0.4, Math.min(1.25, (el.clientWidth - 8) / 816)));
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [editor, bare]);

  const saveTitle = () => {
    if (title === savedTitle.current) return;
    savedTitle.current = title;
    void api.documentUpdate({ id: doc.id, title }).catch((e: Error) => say(e.message, true));
  };

  // The reader's view has no toolbar to hear the shortcut and the button.
  useEffect(() => {
    if (!readOnly || !editor) return;
    const on = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.altKey && e.code === "KeyM") { e.preventDefault(); void addComment(editor, doc.id); }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, [readOnly, editor, doc.id]);

  if (!editor) return null;
  if (readOnly) {
    return (
      <div className={css.wrap}>
        <style>{loaded.css}</style>
        <style>{comments.filter((c) => c.resolved).map((c) => `.pm-editor span[data-comment-id="${CSS.escape(c.id)}"] { background: transparent; border-bottom: 0; cursor: text; }`).join("\n")}</style>
        <div className={css.titleRow}>
          <h2 className={css.title}>{doc.title || tr("Untitled")}</h2>
          {/* Pressing the button must not take the selection away first. */}
          <button type="button" className={css.focusButton} title={tr("Add comment (Ctrl/Cmd+Alt+M)")} onMouseDown={(e) => e.preventDefault()} onClick={() => void addComment(editor, doc.id)}>{tr("Comment")}</button>
        </div>
        <div className={css.pageRow}>
          <div className={css.scroller} ref={scroller}>
            <EditorContent editor={editor} className={`pm-editor ${css.paper}`} style={{ ["--pt" as string]: `${(zoom * 4) / 3}px` }} />
          </div>
          <CommentsPanel editor={editor} docId={doc.id} comments={comments} reload={reloadComments} flush={autosave.flush} fixed />
        </div>
      </div>
    );
  }
  return (
    <div
      className={css.wrap}
      onContextMenu={(e) => {
        const t = e.target as HTMLElement;
        if (!t.closest(".ProseMirror")) { if (!t.closest("input, textarea")) e.preventDefault(); return; }
        e.preventDefault();
        const at = editor.view.posAtCoords({ left: e.clientX, top: e.clientY });
        const issue = at ? issueAt(checksKey.getState(editor.state) ?? [], at.pos) : null;
        if (issue) {
          setMenu(null);
          const c = editor.view.coordsAtPos(issue.from);
          setPopup({ issue, x: c.left, y: c.bottom + 4 });
        } else {
          setPopup(null);
          if (at && editor.state.selection.empty) editor.commands.setTextSelection(at.pos);
          setMenu({ x: e.clientX, y: e.clientY });
        }
      }}
      onKeyDown={(e) => {
        // Page Down at the very end, or Page Up at the very start, reads on into the neighbour.
        if (rows && (e.key === "PageDown" || e.key === "PageUp")) {
          const { from } = editor.state.selection;
          const to = e.key === "PageDown" ? (from >= editor.state.doc.content.size - 1 ? next : undefined) : from <= 1 ? prev : undefined;
          if (to) { e.preventDefault(); useUi.getState().select(to.id); }
          return;
        }
        if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
        const k = e.key.toLowerCase();
        if (k === "f" && !e.shiftKey) setFind({ replace: false });
        else if (k === "h") setFind({ replace: true });
        else return;
        e.preventDefault();
      }}
    >
      {!bare && <style>{loaded.css}</style>}
      {/* A resolved comment keeps its place but loses its highlight. */}
      <style>{comments.filter((c) => c.resolved).map((c) => `.pm-editor span[data-comment-id="${CSS.escape(c.id)}"] { background: transparent; border-bottom: 0; cursor: text; }`).join("\n")}</style>
      <div className={css.titleRow}>
        <input className={css.title} value={title} placeholder={tr("Untitled")} aria-label={tr("Title")} onChange={(e) => setTitle(e.target.value)} onBlur={saveTitle} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
        {!bare && !focus && <button type="button" className={css.focusButton} title={tr("Focus mode (F11)")} onClick={() => useUi.getState().setFocus(true)}>{tr("Focus")}</button>}
      </div>
      <Toolbar editor={editor} sheet={sheet} notes={!isScript} openComments={comments.filter((c) => !c.resolved).length} onComment={side ? undefined : () => void addComment(editor, doc.id)} />
      {headless && (
        <div className={css.bar} role="status">
          <span>{isScript ? tr("This scene no longer starts with a heading, so it reads as a continuation of the one before.") : tr("This chapter no longer starts with a heading, so it reads as a continuation of the one before.")}</span>
          <button type="button" onClick={() => void merge()}>{tr("Merge into the previous document")}</button>
          <button type="button" onClick={() => { keepApart.current = true; setHeadless(null); }}>{tr("Keep separate")}</button>
        </div>
      )}
      {find && <FindBar editor={editor} docId={doc.id} flush={autosave.flush} replace={find.replace} onClose={() => setFind(null)} />}
      {menu && <ContextMenu editor={editor} x={menu.x} y={menu.y} onClose={() => setMenu(null)} />}
      {popup && <CheckPopover editor={editor} popup={popup} onClose={() => setPopup(null)} onDictionaryChanged={() => setGeneration((g) => g + 1)} />}
      <ObjectBar editor={editor} />
      <MentionPopup editor={editor} />
      {isScript && <CuePopup editor={editor} sheet={sheet} cast={cast} keys={cueKeys} addCharacter={addCharacter} />}
      {!side && !bare && (
        <div className={css.strip} aria-label={tr("About this document")}>
          <span>{tr(doc.status)}</span>
          <span>{trf("{n} words", { n: wordsNow ?? countWords(editor.getText()) })}</span>
          {pageCount !== null && <span>{pageCount === 1 ? tr("1 page") : trf("{n} pages", { n: pageCount })}</span>}
        </div>
      )}
      <div className={css.pageRow}>
        <div className={css.scroller} ref={scroller}>
          {prev && <Peek row={prev} way="previous" pt={`${(zoom * 4) / 3}px`} />}
          <EditorContent editor={editor} className={`pm-editor ${css.paper} ${bare ? css.bare : ""}`} style={{ ["--pt" as string]: `${(zoom * 4) / 3}px` }} />
          {next && <Peek row={next} way="next" pt={`${(zoom * 4) / 3}px`} />}
        </div>
        {commentsOpen && !side && !checksOpen && <CommentsPanel editor={editor} docId={doc.id} comments={comments} reload={reloadComments} flush={autosave.flush} />}
        {checksOpen && !side && <ChecksPanel editor={editor} english={language.startsWith("en_")} onDictionaryChanged={() => setGeneration((g) => g + 1)} />}
      </div>
    </div>
  );
}

const countWords = (text: string) => (text.match(/\S+/g) ?? []).length;
