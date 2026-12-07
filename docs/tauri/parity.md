# Parity checklist: egui app → Tauri app

The definition of "done" for the migration (`docs/tauri-migration.md` §8, step
0.2). Every feature of the egui shell as of branch `tauri` (cut from `master` at
`d9b21bd`), found by reading `src/` file by file. Tick `[x]` when the Tauri app
reaches it. **Better:** marks where `tauri-migration.md` §7 deliberately changes
the behaviour. Source files are relative to `src/`.

Notation: `⌘` = Ctrl on Windows/Linux, Cmd on macOS.

Not in scope for parity: `src/history.rs` (replaced by TipTap history, §5.4),
`src/update.rs` and `crates/portmanteau-update` (replaced by the Tauri updater,
§5.10), `src/web.rs` / `update_web.rs` (web build, later §5.11), `--screenshot`
(replaced by `npm run shots`, §6).

---

## A. Shell: window, menus, shortcuts (`app.rs`)

### Layout and chrome
- [x] Top bar: app title, project title, daily-goal meter (`app.rs` top_bar, `ui/stats_window.rs`)
- [x] Top bar search field; Enter hands the text to the Search page (`app.rs`)
- [x] Top bar "Compile {format} again with its last settings" button (5.2e)
- [x] Top bar Split view / Close split view toggle; Show/Hide Editor (pinned) toggle (5.2j)
- [x] Left rail with the ten views, active state, hover names (`app.rs` rail, `icons.rs`). **Better:** lucide icons
- [x] Binder panel (left), show/hide via View menu, Settings and a stub when hidden (`app.rs` binder, binder_stub)
- [x] Inspector panel (right), show/hide likewise (`app.rs` inspector, inspector_stub)
- [x] Panels resize by dragging and remember width (`app.rs`, `settings.rs`)
- [x] Status bar: "Unsaved changes / All changes saved", project kind note (demo / welcome / browser), words in project (`app.rs` status_bar)
- [x] Focus mode (F11): hides binder and inspector; focus bar with "Exit focus" and "{title} · {count} words" (`app.rs` focus_bar)
- [x] Toasts with optional detail and "open file" action (`app.rs` toast_ui)
- [x] Interface text size setting applies everywhere (`app.rs`, `views/settings.rs`)
- [x] Window title shows project name and unsaved mark (`app.rs`)

### Menus. **Better:** native OS menus built with the JS menu API
- [x] File › New project…, Save project, Save project as…, Open project… (done in 1.5, in-window File menu); still open: Open project zip…, Export project as zip…
- [x] File › Open recent (list of paths)
- [x] File › Import Fountain, FDX, DOCX or Text… (opens import review, §H)
- [x] File › Save checkpoint; Compile & export…; Quit
- [x] Edit › Undo / Redo (shortcuts shown; always enabled in Write, not greyed by history state)
- [x] Edit › Search project… (⌘⇧F)
- [x] Edit › Take snapshot; Move document up / down
- [x] Edit › extra items depending on the focused field (`app.rs` menus, line ~1404)
- [x] View › Writing statistics…; Show binder; Show inspector; Focus mode (F11); view switchers
- [x] Insert › Footnote (⌘⌥F), Image…, New chapter, New research note, New character
- [x] Help › About Portmanteau; Help and guides… (opens wiki); Check for Updates… (Tauri updater)

### Keyboard shortcuts (`app.rs` handle_shortcuts, undo_redo_shortcuts)
- [x] ⌘S save, ⌘⇧S save as, ⌘O open, ⌘⇧E compile & export, F11 focus mode
- [x] ⌘Z undo, ⌘⇧Z / ⌘Y redo (rich fields use document history; plain fields keep the field's own undo)
- [x] ⌘⇧F Search page; ⌘F find bar; ⌘H find with Replace
- [x] ⌘⌥F footnote at the caret
- [x] ⌘B / ⌘I / ⌘U marks; ⌘K link; ⌘click follows a link (§E)
- [x] ⌘1…8 set the script element under the caret (`ui/editor/script.rs` ctrl_digit_element)
- [x] Esc closes dialogs, find bar, popups
- [x] Enter confirms single-field dialogs (new character, path)

### Modals and dialogs (`app.rs`)
- [x] New project: working title, kind (done in 1.5); starter matter for novels (5.2c)
- [x] Choose your language (first launch; system language detected)
- [x] About window (feature list, version, licence, support/GitHub links)
- [x] New character (name, role) and "+ New character…" from a cue popup
- [x] Footnote window: text, remove, "printed at the end of the chapter"
- [x] Picture menu window (right-click a picture) and Insert Image dialog with Browse (`image_insert_modal`)
- [x] Compare version / diff window (see §J)
- [x] Path Open / Save As dialog with Browse. **Better:** native file dialogs only
- [x] Replace-project question when there are unsaved changes (`replace_dialog`)
- [x] Quit question: Save / Don't save / Cancel (`quit_dialog`); close guard on window close
- [x] Crash recovery question: Bring it back / Discard it / Decide later (`recovery_dialog`, `recovery.rs`); safety copy refreshed every 2 minutes while unsaved
- [ ] Software update dialog: check, install and restart, skip this version, release page (`update.rs`). Replaced by `tauri-plugin-updater` (§5.10); keep: GitHub only, can be switched off, never installs without a yes
- [x] Delete-document confirmation and "Deleted” toast with Undo (`ui/binder.rs`, `undo_delete`)

### Start-up, sessions, projects
- [x] First launch opens the welcome project (English only so far; translation with the language step)
- [x] Session persistence: last project, view, document, panel sizes restored (`persist_session`, `view_snapshot`, `restore_view`)
- [x] Recent projects list (`settings.rs`, now `portmanteau-config`)
- [R] Open project from path argument / file association (`main.rs`)
- [x] Project zip export and open (`export_project_zip`, `open_project_zip`)
- [x] New project writes starter pages (copyright, dedication, acknowledgements, about the author) for novels
- [x] Dirty tracking: unsaved indicator, `has_unsaved_work`
- [x] Activity tracking while writing (typing and reading seconds, words added/edited/deleted) feeds `stats.record` (`activity.rs`, `app.rs` track_activity)
- [x] Spelling language follows the interface language and the project (`sync_project_spelling`)
- [x] Add to dictionary (personal dictionary file) (`spellcheck.rs`)

### Dev aids → `npm run shots` environment (§6)
- [R] `PORTMANTEAU_VIEW`, `_DOC`, `_THEME`, `_LANG`, `_LANGUAGE_PICKER`, `_PROJECT`, `_SETTINGS_TAB`, `_COMPILE_SECTION`, `_PAGED`, `_PREVIEW_PAGE`, `_FIND`, `_SEARCH`, `_DIFF`, `_ABOUT`, `_IMPORT`, `_STATS`, `_QUIT_PROMPT`, `_SPELLING`, `_GRAMMAR`, `_FOCUS`, `_PIN`, `_SPLIT`
- [x] Test runs never write the writer's config

---

## B. Binder (`ui/binder.rs`)
- [x] Tree with a single "Draft" root; folders and documents, expand/collapse, kind icons
- [x] Row shows word count / excluded marker "(excluded)"
- [x] Select (click), open (double-click / "Open")
- [x] Add to the binder: "New chapter or scene", "New folder"; created in the selected folder, else top of the Draft (`Project::new_document_home`)
- [x] Move selected up / down buttons and context items
- [x] Row context menu: Open, New document, Move up/down, Take snapshot, Exclude/Include in compile, Delete
- [x] Drag and drop reorder: line between rows, highlighted folder, no cycles (`document.move` with parent/index/before)
- [x] Delete with confirmation and undo toast (restores via `document.restore`)
- [x] Empty state "Nothing here yet" with "Create the first chapter"
- [x] Collections: Corkboard, Research notes entries (Research folder itself is hidden)
- [x] Project kind label (Novel, Film, Television, Theatre, Mixed media)
- [x] Hide the binder button
- [R] Virtualised list for big projects (new, §4)

## C. Write view and editors (`ui/editor/`)

### Common
- [x] Paper page with the project's styles; editor zoom out / in (`editor/mod.rs`, `layout.rs`)
- [x] Prose editor: placeholder "Begin at the beginning…", words and reading-time line (`prose.rs`)
- [x] Headings (chapter heading and any style named "heading") draw bold (styles come from the sheet)
- [x] Folder page: name, synopsis, contents list, empty state (`editor/mod.rs`)
- [x] Empty state "Nothing open" with "New chapter"
- [x] Header strip: status, words, pages (`pp`); page count from `export.page_counts`, refreshed after typing pauses
- [x] Continuous / Paged mode switch; Paged is read-only, drawn from the real PDF layout, click a paragraph to edit it in Continuous (`ui/preview.rs`, §4.2)
- [x] Previous / Next neighbouring document strip, optional in Settings (`neighbours.rs`)
- [x] Split view: second editor beside the first with its own document picker (5.2j)
- [x] Pinned writing page beside other views (Show Editor); not beside Research (5.2j)
- [x] Focus button in the editor header (5.2g)
- [x] Undo/redo of typing per document, merging until a pause (TipTap history instead of `history.rs`)
- [x] Tab and Shift+Tab insert/remove a tab in prose fields (`editor/tabs.rs`)

### Script editor (`script.rs`)
- [x] Element styles per medium (screenplay, TV, stage) with the project's sheet
- [x] Style dropdown "Style" in the toolbar; "Dual" dual-dialogue marker
- [x] Tab / Shift+Tab cycle the element style; ⌘1…8 pick directly; next-style on Enter
- [x] Character-cue completion popup (↑ ↓ Enter Esc) and "+ New character…"
- [x] Script text is plain typed blocks parsed from text (`document.update` text)

### Formatting toolbar (`rich_toolbar.rs`, `editor/links.rs`)
- [x] Fixed toolbar: bold, italic, underline, strikethrough, link, paragraph style (done for the main editor in 1.6; other rich fields still to do). **Better:** one toolbar for every rich field (today only research notes and database notes have it; others use the floating popup `inline_format_toolbar`)
- [x] Link dialog: web address or project link; Apply, Remove, Cancel; Edit link…, Open link
- [x] ⌘K link; ⌘click follows; only http/https go to the system opener; email links unsupported (`safe_external_url`)
- [x] Pasting text links addresses in it
- [x] `@` mentions of project items and notes (`ui/mention.rs`); link kinds `item:<id>`, `note:<id>`; broken links shown as "something that no longer exists"

### Pictures (`editor/images.rs`, `app.rs`)
- [x] Insert > Image… with Browse; paste a picture from the clipboard; drop picture files (attach in Research)
- [x] Pictures stored in `assets/images`; need a saved project
- [x] Picture controls (right-click and Inspector): width, fit width, align left/center/right, text wrap, padding, caption, description, remove (`document.picture`)
- [x] "Pictures in this document" list in the inspector
- [x] Picture shown through `pm-asset://` (§5.4)

### Footnotes / endnotes
- [x] Insert footnote at caret (⌘⌥F), edit text, remove; numbered; "Printed at the end of the chapter" (`note.*` commands)

### Spelling (`editor/spelling.rs`, `spellcheck.rs`)
- [x] Spell-check every prose field (toggle in Settings), languages incl. system language
- [x] Spelling strip: count, step through, suggestions, Ignore, Add to dictionary, "Ignore for this session" (done as the toolbar stepper "N problems ‹ ›" plus the marks and popover; Ignore is for this session)
- [x] Right-click a word: correct / ignore / add. **Better:** wavy underline in the text with a click popover (§5.6)

### Grammar (`editor/grammar.rs`)
- [x] English only, offline (Harper); button shown when the spelling language is English
- [x] Strip: step through issues, click a fix, Ignore; waits for a 0.6 s pause; scripts check only action and dialogue
- [x] "Style suggestions" option (`AppSettings.grammar_style`)
- [x] **Better:** blue double underline in the text with popover; keep the strip

### Find in the editor (`ui/find_bar.rs`, `find_ui.rs`)
- [x] ⌘F find bar, ⌘H replace; options case / whole word / regex; "{n} of {total}"; previous / next (Shift+Enter / Enter)
- [x] Replace this match, Replace all (snapshot first); "Search whole project" hand-off
- [x] Highlights matches (`paint_matches`). **Better:** works in every editor mode

## D. Inspector (`ui/inspector.rs`)
- [x] Tabs: Document, Notes, Versions
- [~] Document: status (To do, Outline, Draft, In progress, Revised, Final), label, kind-specific format (Script / Stage), synopsis (rich), include in compile, list in Contents, show title in compile, word target
- [x] Statistics block: words, pages, read time, created and edited dates, "Detailed statistics…"
- [~] Picture controls and list (see §C)
- [x] Notes: author's notes (rich), "Project compass" (rename pending to "Logline", see memory), "Research mentioned here" with Open in Research
- [x] Versions: take snapshot with name, list with Restore and Compare, "latest" mark

## E. Corkboard (`views/corkboard.rs`)
- [x] Cards grouped by part; synopsis editable on the card; kind caption (Scene · screenplay/stage/TV)
- [x] Zoom in/out card size
- [x] "+ New card"; card count; empty state
- [x] Click selects, double-click opens; drag to reorder (also onto another card). **Better:** dnd-kit reorder

## F. Outline (`views/outline.rs`)
- [x] Table: section, label, status, length, Compile flag; filter Everything / Prose / Script; click row to write; total words
- [x] Inline edit of label, status, include flag. **Better:** drag rows to reorder

## G. Research (`views/research.rs`)
- [x] Sourcebook list: search titles/sources/text, kind filter chips with counts, sort, "{shown} of {total}"
- [x] Kinds: Note, Interview, Data, Archive, Image, Place, Audio, Video, PDF, Document, Web page, File, with kind-specific field labels (Who and when, Dataset, Credit, Where…)
- [x] "+ New note", "Paste clipping" (text or image from the clipboard)
- [x] Note editor: title, kind, source, rich body with the fixed toolbar, `@` mentions
- [R] Attachments: add files…, open, show in file manager, remove; need a saved project; checks via the API only
- [x] "Mentioned in" list; delete note and files with confirmation; also listed in the binder as a research document
- [x] Empty state; dropped files attach

## H. Database (`views/database.rs`)
- [x] Kinds characters, places, events, props, custom; list with tags shown; search names/tags/notes; tag filter chips
- [x] "+ New item", "Characters from scripts" (`item.from_cues`, with preview/result toasts)
- [~] Item editor: title, colour, tags (comma-separated, "used elsewhere" suggestions), rich notes with toolbar and `@` links, delete
- [~] "Linked from" and "Appearances" (derived); click opens at the first place (`CaretRequest`)
- [x] Empty state "Nothing catalogued yet"

## I. Search (`views/search.rs`, top-bar field)
- [x] ⌘⇧F page; query, options (case, whole word, regex), groups (Manuscript, Front & back matter, Research, Database), parts (text, synopsis, notes)
- [x] Results grouped by document with counts "{total} results in {n} places"; click opens with the match selected
- [x] Replace: Replace all, in one document, just this one; snapshots first

## J. Versions (`views/history.rs`, diff modal in `app.rs`)
- [x] Checkpoints: save with label, list (manual / export / milestone), restore with project rollback toast
- [x] Snapshots: per-document list, compare, restore
- [x] Fourteen-day words chart
- [~] Diff window: paragraph-level, added/removed, per-change revert (`snapshot.revert`), "Restore this version"

## K. Project page (`views/project.rs`)
- [x] Title, subtitle, author, genre, logline, contact, draft label and date ("Use today's date"), cover picture (choose / remove), daily goal, "More goals and statistics…"

## L. Compile (`views/compile.rs`, `ui/preview.rs`)
- [x] Format cards for nine formats; Output / Contents / Layout / Styles sections
- [x] Destination: folder with Browse, filename, open the file, "Compile {format}" with success/failure toast
- [~] Per-format settings (cover: EPUB switch plus choose/remove of the project cover; own per-format cover picture and "reset to base" not built): global font, paper (size, width, height), book margins and facing pages, chapters on right-hand pages, custom margins, header/footer (page numbers, left/right, first page, fields like page number, title, author, chapter), body start page
- [~] Per-element type styles for the format ("Type for this format" card; reset to base not built)
- [x] Script options: title page, scene numbers, synopses, author notes, "write each script as its own file"
- [x] "Compile as" manuscript type (Prose / Screenplay / TV / Stage); scope whole book, subtree, selected binder item
- [x] Included/excluded document list with words and pages
- [x] Front matter / body / back matter flags, notes placement, Contents (heading, place after, entries), chapter numbers, hyperlinks switch
- [x] Live paged preview of the compile (`pdf_layout`, §4.2)

## M. Settings (`views/settings.rs`, `appearance.rs`)
- [x] Tabs: Preferences, Display/Appearance, Writing, New-project defaults, This project (styles)
- [x] Preferences: spell-check on/off, grammar style suggestions, neighbouring documents, check for updates automatically + Check now, interface text size, interface language, spelling language, show binder/inspector
- [x] Styles: every named paragraph style of each writing mode (look, add, rename, remove, what Enter moves to), script page margins, live preview; Save as defaults, Apply defaults to this project, Reset defaults (5.2h, 7.1)
- [x] Appearance: themes, duplicate, import, export, delete, per-colour editor (5.2i). The egui hue/saturation/lightness sliders and live preview card are not ported (colour pickers instead)
- [x] Language files: import, export template, export this language, export welcome template/text; folder shown
- [x] Settings saved to the same `config.json` (§5.9)

## N. Statistics window (`ui/stats_window.rs`)
- [x] Tabs: Overview, Charts, Documents, Writing style, Goals & badges
- [~] Time and words, habits, streaks, day/week/hour charts, per-document table
- [~] "How it reads" analysis (sentence length, reading ease, dialogue share, -ly words, word variety, most-used and echoed words), whole manuscript or one document
- [x] Goals (words and minutes, day and week), progress meter in the top bar, encouragement and badges

## O. Command desk (`views/agent.rs`)
- [x] Searchable command list, payload editor, "Fill example", Run, response pane, Clear

## P. Import (`ui/import_review.rs`)
- [x] Review window before anything is added: file chooser with Browse, "How to read it" (Automatic / Fountain / FDX / DOCX / text), split option, add cues to Database, target folder
- [x] Details found, paragraph-style mapping (heading N, title, project style, new style, auto, skip), documents to create, warnings
- [R] Remembers choices in the config (`AppSettings.import`)
- [x] Import button count text; success/failure toasts

## Q. Interface language and themes
- [x] `tr()` / `trf()` in TypeScript reading `assets/languages/*.json` and the user `languages` folder; French and Spanish built in (§5.7)
- [x] Template generator scans `tauri/src/**/*.{ts,tsx}`
- [x] Theme palettes load from the user `themes` folder unchanged; print previews stay white

## R. Output and API (shared crates, no UI work, must keep working)
- [x] All `portmanteau-api` commands, CLI and MCP unchanged (new commands: `style.css`, `spell.check`, `spell.suggest`, `export.layout`, `document.update` with `content`)
- [x] `project-changed` events (§5.3)

---

## Questions for the owner (before phase 1)
1. **Editor tabs:** the plan (2.5) says "editor tabs and split if egui has them". egui has split view and a pinned page, but **no tabs**. Proceed with split and pinned only?
2. **Node.js:** the machine has Node 18; Phase 1 needs Node 22 via `nvm` (user-level, no sudo). OK to install?
3. **e2e tooling:** `sudo apt install webkit2gtk-driver` and `cargo install tauri-driver` are needed for `npm run shots` (step 1.6). Fine to do those later, at that step?
4. **"Project compass":** memory notes a pending rename of the inspector label to "Logline". Do it in the Tauri inspector straight away?


`[R]` = moved to `docs/roadmap.md` by the owner (2026-12-07); not needed for switch-over.
