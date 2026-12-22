# Roadmap and next work

Only what is still open, ordered by usefulness to the writer. Finished plans
were removed on 2026-11-22; the git history keeps them, and `docs/notes.md` is
the running build log. Read `AGENTS.md` first for the architecture and rules.

**The goal:** an all-in-one, friendly app where a writer plans, researches and
writes, brings existing work in from other programs, and gets it out as
ebook, print and manuscript formats, all from one project.

> The RTF exporter was removed on 2026-11-25 (owner: not a useful format).

## Now: releases, updates and the web build

Plan, status and deviations: `docs/release-and-updates-plan.md`. Built and
working (owner tested 2026-11-29): tagged releases, the update icon and panel and
signed in-app install on Linux, Windows (after the SmartScreen warning) and Mac
(from a DMG; a downloaded `.app` run from its folder is read-only, and the update
says to move it to Applications). The browser version is built (app shell,
projects kept in the browser, zip open/export, the Pages workflow). Importing
manuscripts works in the browser (2026-11-29: file picker or drop, bytes through
`document.import`'s `data` + `name`) and desktop-only actions show a notice
(`web::desktop_only`). By decision (owner) pictures, research attachments and
clipboard paste in the browser can wait, perhaps for ever.

**Done when** a non-programmer can download the app for their system, is told
when a new version is out, installs it from inside the app, and can open the
web version in a browser.

## Publishing: ebook and print

What exists: EPUB, and PDF with embedded fonts at US Letter, A4, A5 and trade
paperback, with per-format margins, title page, contents and scene numbers.
Still to do, roughly in order:

1. EPUB against stores' rules: `epubcheck` 5.4 passes on the demo book (prose,
   TV, stage, with a cover) and on an empty compile (that one was rejected: an
   empty navigation list; fixed 2026-11-29). It already has a nav document and
   one XHTML file per chapter. Not yet checked: a book with pictures and links.
2. ~~PDF hyperlinks, copyright-page skeleton, contact line on prose title pages~~
   done 2026-11-29 (PDF links: web addresses only; `note:` links print as text).
3. Print extras: bleed and crop marks, mirrored margins and a gutter for
   two-sided print, a cover wrap sized from the page count.
4. Per-document compile overrides (font, spacing) for mixed manuscripts. (The
   top bar's Compile button, which compiles with the last settings, is done.)
5. A 60,000-word novel compiles to a PDF with consistent chapter openers, page
   numbers and margins on A5 and trade paperback, and opens cleanly in Calibre.

Keep every setting in `ExportSettings`; the Compile screen stays a view of it.

## Import: what is left

The importers live in `crates/portmanteau-import`, one module per format over a
shared `Imported` result. The review screen (split, title-page details, style
mapping, remembered choices) is done (`src/ui/import_review.rs`). Not done yet,
by value:

0. ~~Scripts import as one document per scene~~ done 2026-11-29 (`split_into_scenes` in `portmanteau-import/src/lib.rs`).
1. ~~Dual dialogue~~ done 2026-11-29 (`dual-character` paragraph style, `Block.dual`, `script::dual_groups`; side-by-side in PDF/DOCX/HTML/TXT; the editor tints it and may later show true columns). Centred text and Fountain outline markers are still flattened.
2. Word: hyperlinks, PNG/JPEG pictures and footnotes/endnotes are done (2026-11-29). Still not carried:
   tables, tracked changes,
   comments, GIF/EMF pictures, and pictures inside a line of text (each goes on
   its own paragraph).
3. ~~Character extraction from script cues~~ done 2026-11-29 (`item.from_cues`;
   import review checkbox and a Database page button).
4. ~~Markdown reader~~ done 2026-11-29 (`markdown.rs`; pictures are skipped).

## ~~Drag-and-drop binder~~ (done 2026-11-28)

Dragging binder rows reorders them and moves them between folders (a line
between rows, or a highlighted folder; a closed folder opens after ~0.6 s).
It goes through `document.move` with `parent` + `index` (or `before`), backed
by `Project::place_document`. Not done: auto-scroll while dragging near the
edge of a long binder, undo for the move (item 5 of the next-work list).

## Binder: several at once, merge, split, and reading on (asked 2026-11-29)

Asked for by the owner, not started:

1. **Select several documents** in the binder and act on them together: move,
   delete, include/exclude, and the right-click actions. Checkboxes may be easier
   to build and to use than Shift/Ctrl-click; try them first (a "select" mode that
   shows a checkbox on each row), then add Shift-click ranges if wanted.
2. **Merge documents:** concatenate the selected documents, in binder order, into
   one (the first keeps its title, id and metadata; the others are removed after
   their text is appended, and a snapshot of each is kept so it can be undone).
   A command first (`document.merge`), then the UI.
3. **Split a document** at the caret (or at a chosen paragraph): a scene becomes
   two documents, the second titled from its own first scene heading or
   "<title> (2)". Command `document.split`, then Edit/right-click entries.
4. ~~**Reading on**~~ Done 2026-12-01 as neighbour strips (`src/ui/editor/neighbours.rs`, `Project::neighbour_document`, setting `show_neighbours`); not continuous scroll. Original ask: at the end of a scene (a short script document) there should be
   an easy way to keep reading: a "Next scene" / "Previous scene" control and
   Page Down/Up at the end of the text, or a continuous-scroll mode that lays
   the following documents under the current one (the Paged view already knows
   the compiled order). Decide between them with the owner when it is built.

## Review: what is done and what is left

Done (2026-11-29, owner's choice of scope): Compare works paragraph by paragraph
(`portmanteau-core/src/revision.rs`); each run of changes is numbered and can be
undone on its own with `snapshot.revert` (the compare window's "Undo this
change"). Not wanted: word-level accept/reject. Left, if wanted later: a
word-level diff inside a changed paragraph, "keep" marks, and a Markdown or HTML
review export with additions and removals marked. No server.

## Undo beyond document text

Undo covers a document's body, synopsis and notes, research notes and database
item notes (`src/history.rs`). Deleting a document (and what is inside it) can be
undone with Edit > Undo, or Ctrl+Z when nothing is being typed in
(`document.delete` returns what it removed; `document.restore` puts it back; a
research note comes back without its attached files). By decision (owner,
2026-11-29) binder moves and renames are not undoable. Not done: replace in the
editor's own history (use Versions) and a visible history list.

## Collaboration, later and deliberately

Being explored again (owner, 2026-12-21), with beta readers who comment as the
first case and no simultaneous editing. The options, the reasons and the proposed
first version are in `docs/collaboration-options.md`. Beta-reader rounds are
built (`docs/beta-review-plan.md`, branch `beta-reader-review`).
Shared edits, links through a private relay, desktop exchange and Word comments were built
on 2026-12-22 (stacked branches `shared-edits`, `share-links`, `desktop-exchange`,
`word-comments`; not yet tried by two real people). Still open: a password on links, merging a newer version into a co-writer's
copy, Word tracked changes, word-by-word merging within a paragraph.

## Statistics, goals and encouragement (first version 2026-11-26)

Done: activity log in hourly buckets per document (`portmanteau-core/src/activity.rs`),
typing and reading time from input (`src/activity.rs`), added/edited/deleted
words from the undo history's closed steps, goals (daily and weekly, words or
minutes), streaks, badges and kind messages (`progress.rs`), prose analysis
(`analysis.rs`), and the Writing statistics window (`src/ui/stats_window.rs`)
with the top-bar meter. Still to do: analyse scripts (dialogue by element),
per-document and per-chapter style comparison, a pacing view across chapters,
restore/paste not counted as writing, rest days that keep a streak, a weekly
summary, export of the log as CSV, and a "write today" reminder (needs no
daemon: only when the app is open).

## Saving and safety (2026-11-26)

Policy (owner): like a word processor, a project's folder is written only when
the writer saves (Save, or Save in the quit question). Nothing autosaves over it.
Done: while a project has unsaved changes a safety copy is refreshed every two
minutes in `<config>/recovery/` (`src/recovery.rs`; a saved project's copy is
just its own files and remembers its folder); a quit/close question for any
project with unsaved changes (Save, Don't save, Cancel); the copy is offered
back at the next start if the app stopped some other way, and is kept when New or
Open replaces an unsaved project or an update restarts the app. New, Open, Open recent and Open zip ask the same question
when they would replace an unsaved project (2026-11-29). Each saved project also
remembers where it was left (screen, document, zoom, Paged or Continuous,
inspector tab, caret) in the config's `project_views`. Not done: tidying the
large nested checkpoints older projects contain.

## Smaller items

- Keyboard navigation in the binder (arrows, collapse and expand, rename); rename
  documents inline, not only in the inspector.
- Search filters (title only, current part) and search inside the Paged view.
- Lists (bullets, numbering) need a list concept in the text model first.
- A character relationship map derived from appearances; project statistics
  (scenes per part, dialogue versus action, reading time).
- An optional dark theme on the same colour tokens (`src/theme.rs`).

## Decision: one editor, pages come to it

The continuous editor is one egui `TextEdit` over the whole document; page
layout comes from the exporter's own text engine. Editing directly on the
exported pages would need a second editing engine, so every editing feature
would be written twice. Instead the single editor learns about pages:

- Done: Paged shows the real compiled pages; clicking a paragraph in Paged opens
  Continuous with the caret there (`CaretRequest`, `hit_source`). Paged stays
  read-only.
- Tried and removed: "PAGE N" markers in the continuous view. The editor wraps
  with egui and the PDF with its own engine, so markers sat a line or two off the
  printed breaks. Revisit only if the editor's wrap width is made to match the
  page's text width.
- Layout lines carry `PdfSource` (document, paragraph, offset, line) so they can
  point back at the text; offsets are approximate by a few characters.

## Interface

The look is light and quiet: warm-gray chrome, soft-white paper, the manuscript
dominating (`src/theme.rs`, brief in `docs/ui-style-guidelines.md`). Keep
reducing persistent control rows in workspaces as they are touched (Compile still
carries a long format list), and put any dark theme on the same tokens.

## Compile redesign (agreed 2026-11-23)

Done (2026-11-23, uncommitted at the time of writing):
- Contents / Layout / Styles tabs; one "What goes in" list replaces the
  Manuscript and Scope dropdowns (`Project::compile_types_in`).
- One style editor (`views::style_editor`): type picker, style picker, one form.
  Used by Compile (per format) and Settings. The stylesheet editor (next-style
  rules, display uppercase, script margins) stays in Settings only.
- Trim sizes (5x8, 5.25x8, 5.5x8.5, 6x9, B-format, A4/A5/Letter, Custom w x h),
  `mirror_margins` (left = inside, right = outside; PDF shifts left-hand pages,
  DOCX writes `w:mirrorMargins`). Automatic mirrored margins
  are 23 mm inside, 17 mm outside.
- Headers and footers: `HeaderFooter` is now six slots with fields
  (`{page} {pages} {title} {author} {chapter} {chapter_number}`), right/left-hand
  variants, a first-page variant per region, no header on chapter openers, and
  front matter / body / back matter regions (same as body, custom, none; own
  numerals; restart numbering). PDF only; scripts keep their own top-right number.
- Project cover (`Project.cover_image`, command `project.set_cover`) with a
  per-format override and `include_cover`; EPUB uses it, and prose PDF opens with it
  as an uncounted first page (`add_cover_page`, added after numbering and mirroring so
  the title page stays page one). DOCX cover: not yet.

Not done / next:
- **Per-document sections** ("start a new section", same as previous) on top of
  the front/body/back regions.
- DOCX headers and footers are DONE for the whole file using the body templates
  (Word fields PAGE/NUMPAGES/STYLEREF, odd/even, `titlePg`, page-number format
  and start). Still PDF-only: front/back regions, a bare title page, no header
  on chapter openers (need real Word sections).
- **Pictures in prose** (owner: important). FIRST PASS DONE 2026-11-24: a
  picture on its own paragraph is drawn by PDF (krilla), DOCX (inline drawing),
  EPUB (packaged `images/`) and HTML (data URI), centred, scaled
  to the measure, PNG/JPEG only, read from `<project>/assets` (`picture.rs`;
  `Project.asset_root` carries the folder). The Compile preview draws them too.
  Second round 2026-11-24: a picture's caption prints under it in every writer
  (generated paragraph in `prose_paragraphs`; PDF keeps it on the picture's page);
  Insert image offers Small/Medium/Large/Full width (default 4.5 in).
  Third round 2026-11-24: position (left/centre/right), "text wraps around it"
  and padding, like Word's Position/Wrap Text. Model: `ImageObject.align/wrap/padding`;
  command `document.picture` (MCP `update_picture`); the inspector's Document tab
  lists each picture with Width, Position, Wrap, Space around, Caption and
  Description. PDF (and so the Compile preview) really wraps text beside the
  picture (`Flow.float`, `wrap_chars_with`, caption set inside the picture's
  width); HTML/EPUB float a `<figure>`; DOCX writes an anchored picture with
  square wrapping (its caption prints as the line after).
  The editor wraps too (2026-11-25): `script_flow_galley` treats a wrapped picture as a
  float box (`FloatBox`) and lays the following paragraphs out narrower beside it,
  splitting a paragraph that passes the picture's bottom (`job_from_char`).
  STILL TO DO: pictures inside a line of text; numbered figures; a picture's controls on the
  picture itself (click to select, drag handles); picture edits in undo; GIF/WebP; Markdown/Fountain/FDX (placeholders); large-image downsampling. Old note: the PDF writer draws no pictures (it prints `[Image]`), so no cover page in PDF
  and no inline pictures. Needs picture support first.
- "Start chapters on a right-hand page": DONE for prose PDF (`chapters_start_right`; blank left-hand pages carry no furniture but count in the numbering). Not yet DOCX (page-break-before odd page needs section breaks).
- `.tex` export (text writer over `content` and `layout`; no TeX dependency).
- **Table of contents customization** (the last item of this work): title text,
  depth (parts/chapters/scenes), page numbers on/off, dot leaders, which
  documents appear, numbering style, per-level styles, and a real linked TOC in
  PDF/EPUB.
- Grey out style properties that do not apply to a format (EPUB ignores some).

- Table of contents: heading, page numbers, dot leaders, placement, entry wording (headings/titles/numbered, `toc_entries`), a per-document "List in Contents" switch (`Document.list_in_contents`) and clickable PDF entries are done (2026-11-29). Depth and per-level styles are not meaningful yet: a Part folder prints nothing of its own, so the list has one level. Do them when parts get a printed title page. Still to do: page numbers in DOCX (needs a TOC field), EPUB/HTML styling.

## Footnotes and endnotes (2026-11-29)

Done: a note is `InlineContent::Note` (marker in the text, its own text inside);
Insert > Footnote (Ctrl+Alt+F), numbered badges in the editor, `note.*` commands;
endnotes at the end of each chapter in every prose writer (`content::endnotes`);
PDF footnotes at the foot of the page (`Flow::foot`, `ExportSettings.notes_at`);
Word and Markdown notes import. Not done: real Word footnotes (DOCX prints
endnotes), endnotes at the end of the book, notes with formatting (note text is
plain), notes in scripts, search inside notes. EPUB (and HTML) notes are linked markers with `epub:type` footnote asides, which e-readers open as popups (epubcheck clean).

## Grammar follow-ups

- Underline flagged phrases in the text (a second colour beside the spelling squiggles) and a right-click menu with the fixes.
- French and Spanish grammar: re-check LingoTweaker (LanguageTool port) and Harper's language plug-ins.
- Grammar in synopsis, notes and research notes; a per-rule off switch; project names exempted from rules.

## Tauri app: later (owner, 2026-12-07)

Not needed for the switch-over; do after it.

- Open a project from a command-line path or a file association (`main.rs` in the egui app does it).
- Remember the import choices (split, details, style maps) in the config (`AppSettings.import`).
- Research attachments: open, show in the file manager.
- A virtualised binder list for very large projects.
- Reopen the last project at start (the last page and document are already restored).
- Translate the welcome project in the Tauri app; export the welcome template and text.
- A language question on the very first screen (today the system language is applied silently).
- Compile: a cover picture of its own per format; "reset to base" for per-format type styles.
- The remaining dev-aid environment variables of the egui app (`PORTMANTEAU_PAGED`, `_FIND`, `_SEARCH`, `_DIFF`, `_ABOUT`, …); the Tauri app has VIEW, DOC, THEME, PROJECT, RECOVERY and SHOTS.
