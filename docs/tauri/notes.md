# Tauri migration: build log

One entry per step of `docs/tauri-migration.md` §8: what was built, what was
verified, what was not.

## Phase 0: inventory

**0.1** Created branch `tauri` from `master`; brought over
`docs/tauri-migration.md` and `experiments/tauri-shell/` from
`claude/tauri-vs-egui-architecture-b3znra` (the spike is deleted in step 1.7).
Verified: branch exists, files committed, `master` untouched. Nothing pushed.

**0.2** Wrote `docs/tauri/parity.md`, the checklist of every egui feature, from
reading `src/` (shell, binder, editors, inspector, every view, dialogs, shortcuts,
dev aids). Found that egui has no editor tabs (only split view and a pinned page).
Verified: file written; feature list built from the menus, shortcuts and every
`tr()` text in each source file. Not verified: items inside `src/ui/editor/links.rs`,
`layout.rs` and `settings.rs` were summarised from their text strings and key
handling rather than read line by line; a second pass will happen as each phase
reaches them. No code changed, so no build or test was run.

## Phase 1

**1.1** Scaffolded `tauri/` (Vite, React 19, TypeScript strict, Zustand; Node 22 pinned in `.nvmrc`)
and `tauri/src-tauri` (crate `portmanteau-desktop`, a member of the root workspace). The bridge is one
async `execute` command that runs the API on `spawn_blocking` (`bridge.rs`); TypeScript reaches it only
through `tauri/src/api/`. The window shows project info from the demonstration project. Icon copied from
`assets/icon/icon.png`.
Verified: `npm run typecheck`, `npm run build`, `cargo build -p portmanteau-desktop`, `cargo build --workspace`
and `cargo test --workspace` all pass; the egui app is unchanged.
Not verified: the window itself was not opened (no dev server by rule; `npm run shots` arrives in 1.6);
`npm test` has no tests yet; `tauri build --debug --no-bundle` not run (same compile as the cargo build);
`tauri-driver` not installed yet (needed at 1.6). Dependencies: react/react-dom (UI), zustand (view state),
vite + plugin-react (build), vitest (tests), @tauri-apps/api and cli (shell), all named in the plan.

**1.2** Shared types. `ts-rs` 12 is an optional dependency behind a cargo feature `ts` in `portmanteau-core`
and `portmanteau-api`. Derived `TS` on `RichDocument` and its parts, `Document` and its parts, `StyleSheet`,
`ParagraphStyle`, `ElementStyle(s)`, `ElementKind`, `ApiResponse`, and a new named struct `DocumentRow` (the
rows of `document.list`, which were an ad-hoc `json!`). Large integers are written as `number`. The test
`crates/portmanteau-api/tests/ts_bindings.rs` regenerates the types in a temporary folder and fails if
`tauri/src/api/types/` differs; `UPDATE_TS_BINDINGS=1` rewrites them. `tauri/src/api/index.ts` now has typed
wrappers (`documentList/Get/Update`, `styleGet`, `projectInfo`) that raise an error on a failed reply;
Vitest covers the bridge with a mocked `invoke`.
Verified: `cargo build --workspace`, `cargo test --workspace`, `cargo test -p portmanteau-api --features ts`
(includes the staleness test), `npm run typecheck`, `npm test`, `npm run build`.
Not verified: the window itself; only a few commands are wrapped so far (more are added as views need them);
types for the remaining model structs (Project, ExportSettings, …) come with the views that use them.
Dependency note: `ts-rs` generates TypeScript from Rust types so the two cannot drift.

**1.3** Change notifications (§5.3). `Workspace.revision` (a counter) goes up through `touch()` on every
change in `portmanteau-api` (32 former `dirty = true` sites) and on save; project new/open/open_zip keep
counting instead of resetting. The bridge reply now carries `revision`, and when a command moved it the
bridge emits the Tauri event `project-changed {revision, command}`. On the web side `api/events.ts` listens,
and the Zustand store `state/project.ts` remembers the revisions this window caused itself, so a view can
tell its own changes from others (an agent or the CLI) and only reload for the latter.
Verified: `cargo build --workspace`, `cargo test --workspace` (new: `tests/revision.rs` 3 tests, two bridge
unit tests for event-on-change and no-event-on-read), `cargo test -p portmanteau-api --features ts`,
`npm run typecheck`, `npm test` (4), `npm run build`.
Not verified: the window itself; no view uses the listener yet (the shell layout in 1.4 will).
egui's own `dirty = true` sites in `src/` are untouched on purpose (egui does not use revisions).

**1.4** Shell layout. `tauri/src/shell/`: top bar (name, project title, search box that does nothing yet), left
rail with all eleven pages (lucide icons, labels through `tr()`), read-only binder tree (`binder/tree.ts`
builds the tree from `document.list`, leaves Research out like egui, folders collapse), centre page placeholder,
inspector placeholder (title, words, status of the selected document) and status bar (saved/unsaved dot, words,
pages). Binder and inspector widths drag and are remembered (localStorage for now; moves to the shared config
in step 1.5+). The shell reloads on every `project-changed`. Theme: Light palette values from
`src/theme/palette.rs` as CSS variables in `theme/tokens.css`; Liberation Sans/Serif and DejaVu Sans are
bundled in `tauri/public/fonts` and loaded by `theme/fonts.css`. `i18n/index.ts` has `tr`/`trf` that return the
English text; reading `assets/languages/*.json` and extending the template generator to scan `tauri/src`
come with the language step, so the new English texts are not in the template yet.
New dependency: `lucide-react` (icons, named in the plan).
Verified: `npm run typecheck`, `npm test` (8 tests: tree building, panel widths, tr/trf, bridge, store),
`npm run build`. Not verified: how it looks (no window opened, no screenshot until step 1.6), the
inspector label "Logline" is not needed yet.

**1.4 follow-up** The owner asked for the Solar "bold duotone" icon set, so `lucide-react` was removed and
`@solar-icons/react` (MIT package; the icons are by 480 Design, **CC BY 4.0, so the About text and README must
credit them** before release) is used. All icons are named once in `tauri/src/shell/icons.ts`. The binder hides
the top-level "Research" folder as egui does.

**1.5** Projects: new, open, save, save as, recent, welcome. New crate `portmanteau-config` holds the
`config.json` handling (path, load, save, recent projects, Save-As suggestion) that used to live in
`src/settings.rs`; the egui shell now uses it on desktop (the browser build keeps its own storage code), so both
shells read and write one file. The Tauri bridge opens the last project at launch, or the welcome project on a
first launch or when it has gone missing (`PORTMANTEAU_PROJECT=<path>|welcome|demo` overrides, as in egui); a
successful `project.open`, `project.open_zip` or `project.save` remembers the folder as last/recent. A second
Tauri command `app_info` gives the window the recent list, the Save-As suggestion, the "welcome project is
untouched" flag and a one-time notice. Native dialogs come from `tauri-plugin-dialog` (folder picker, save
dialog, the "discard unsaved changes?" question), wrapped in `src/api/dialogs.ts`. In the window: an in-window
**File** menu (New project…, Open project…, Open recent, Save, Save as…), Ctrl+N/O/S/Shift+S, a New project
dialog (title and kind) on the browser's own `<dialog>`, and a status bar showing the project path or
"Welcome project · in memory, not saved yet" plus short messages (saved, errors). Native OS menus (plan §5.7)
come later; the in-window menu is the stand-in and uses the same actions.
Verified: `cargo build --workspace` and `cargo test --workspace` (new: config round trip, bridge remembers
only open/save, startup choices), `npm run typecheck`, `npm test` (13), `npm run build`.
Not verified: the dialogs and menu in a real window (needs a human click-through: File › Save as…, reopen from
Open recent, New project). Not done yet: open/export project zip, starter matter for a new novel, translated
welcome project, first-launch language question, closing the window with unsaved changes.

**1.6** The prose editor and the screenshot tool.
Rust: `document.update` now takes `content` (and `synopsis`/`notes`) as a whole RichDocument, refusing a
malformed one without changing anything; new command `style.css {id|sheet}` answers `{css, sheet}` where the CSS
comes from `portmanteau_export::editor_css` (one rule per paragraph style, `.pm-editor p[data-style="…"]`,
every point value `calc(N * var(--pt))`, kerning and ligatures off, style ids checked before they reach a
selector). Not added to MCP on purpose (it is a UI helper). `tests/editor_save.rs` also writes/compares
`tauri/tests/fixtures/rich-documents.json` (`UPDATE_TS_FIXTURES=1` rewrites).
Web: `editor/schema.ts` (strict TipTap schema: styled paragraphs, bold/italic/underline/strike/link, hard
break, picture and note atoms, Enter-at-end applies the sheet's next style, only http/https links),
`editor/convert.ts` (RichDocument <-> ProseMirror JSON; round trip passes for all 90 fixture fields plus a
hand-made case with every inline kind), `useAutosave` (600 ms after typing stops, at once on blur, document
switch and leaving), `ProseEditor` (loads document + sheet, remounts per document, reloads when someone else
changes the project, shrinks the page to fit a narrow window, title box), `Toolbar` (paragraph style, B/I/U/S,
link dialog, undo/redo). The shell opens the first chapter, or "Start here", like egui.
Tests: paste of headings/lists/tables/pictures gives only default-style paragraphs; Enter rule; link
filtering; autosave timing (jsdom; the tests need Node 22, as `.nvmrc` says).
`npm run shots [name]` (WebdriverIO + `tauri-driver` + WebKitWebDriver) saves PNGs in `shots/tauri/`;
shots: write, write-script, welcome. It starts the app with `PORTMANTEAU_SHOTS=1` (config read-only, demo
project) and applies `PORTMANTEAU_VIEW`/`PORTMANTEAU_DOC` through `app_info`. `PORTMANTEAU_THEME` is read
but there is only the Light theme so far. `npm run e2e` types into the real window and checks the text
reached the project through autosave (passes). Both need `cargo install tauri-driver` and a debug build:
`npm run tauri build -- --debug --no-bundle`. Screenshots do not depend on windows covering the app, but the
keyboard test may if another window steals focus.
Verified: all of §6 except `tauri build` bundling; looked at the three PNGs (prose and screenplay pages show in
their own styles, welcome project text is readable).
Not done in the editor yet (later steps): pictures and notes cannot be inserted yet (they display as
placeholders), `pm-asset://` pictures, Ctrl+K and Ctrl/Cmd+click on links, Tab cycling in scripts,
character-name completion, `@` mentions, spelling/grammar underlines, find bar, window-close flush (blur and
switch already flush), positions module, 100,000-word performance check, rich synopsis/notes editors,
Paged mode, zoom control.

## 1.7 Spike removed, page-fit fix

- Deleted `experiments/tauri-shell/` (everything it proved now lives in `tauri/`).
- Owner report: the page visibly shrank ~100 px for half a second whenever a document opened. Cause: the fit-to-window zoom started at 1 and was corrected after the first paint. Now it is measured before the first paint (`useLayoutEffect`) and the scroller keeps its scrollbar gutter so the width cannot change when the scrollbar appears. Not re-checked by eye by me; please tell me if it still moves.

## 2.1 Script editing

- New command `item.list` (kind optional; MCP `list_items`; AGENTS.md row; test) and TS types `DatabaseItem`/`ItemKind`.
- Scripts: Tab/Shift+Tab cycle the style through the sheet, Ctrl+1…8 pick one of the first eight, Enter at the end of a paragraph starts its next style (1.6), a "Dual" toggle shows on cue paragraphs (the model holds dual dialogue as the `dual-character` style, nothing more). In prose Tab writes a tab and Shift+Tab removes one tab or up to four spaces.
- Character-name popup (`editor/CuePopup.tsx`, logic ported to `editor/script.ts` with tests): opens while typing in a cue or in a fresh empty cue; ↑ ↓ Enter Esc; the other half of the exchange comes first; Enter moves on to dialogue. An unknown name offers "+ New character", which adds it to the database directly with the typed name (egui opens a name-and-role dialog; **not done**: that dialog).
- Checked in the real window: `npm run e2e` now also runs `e2e/script.mjs` (Tab, Ctrl+3, popup, Enter). Passed.

## 2.2 Links, pictures, notes

- New command `image.add` (copies a PNG/JPEG into the saved project, returns the `ImageObject`; MCP `store_image`; test). `portmanteau_export::read_picture` is the one checked reader of project pictures.
- `pm-asset://localhost/<asset id>` is a Tauri URI scheme answered by `bridge::asset_response` (404 for anything but a checked PNG/JPEG below `assets/`, tested). The editor draws pictures as `<img>` sized in points (`calc(N * var(--pt))`), aligned/wrapped by attributes. Checked in the real window (`npm run e2e` → `e2e/picture.mjs`: the browser decoded the image, selecting it shows its bar).
- Insert image… dialog (Browse, description, caption, own paragraph, size) and a bar for a selected picture (size, side, wrap, caption, description, remove). Notes (prose only): ✎ inserts one, a selected note shows a text box; numbering by CSS counter.
- Links: Ctrl/Cmd+K opens the link dialog; Ctrl/Cmd+click follows (http/https through `tauri-plugin-opener`, validated in `api/dialogs.ts`; `note:<id>` selects that document).
- **Not done:** pasting/dropping pictures, padding control, the "pictures in this document" list, ⌘⌥F, project-link choice in the link dialog, Edit/Open link menu, the New character dialog, notes with several styles (a note is plain text lines, as `note.update`). Link following and the Insert dialog's Browse button were not clicked by me.

## 2.3 Positions, 2.4 Spelling and grammar

- `editor/positions.ts` is the one place that converts text positions (UTF-8 bytes within a paragraph for spelling and grammar, characters for notes and find, document-wide characters, ProseMirror positions). Tests cover accented letters, emoji, hard breaks, pictures and notes and round trips (7 tests).
- New commands `spell.check` (id or text, optional `paragraphs`), `spell.suggest`, `spell.add`, `spell.ignore`, `spell.language`; `grammar.check` also takes `paragraphs`. MCP tools `check_spelling`, `suggest_spelling`, `add_to_dictionary`. The Hunspell dictionaries moved from `src/spellcheck.rs` into `portmanteau-core::spell_dict` (the egui shell re-exports them) so the API can load them. The personal dictionary and the spelling language live in `Workspace.spell`, survive opening another project, and the Tauri bridge saves them to the shared `config.json` (read at start-up).
- The editor: red wavy underline for spelling, blue double underline for grammar, as ProseMirror decorations kept in plugin state (`editor/checks.ts`) so they follow edits; checked once on opening and then only the changed paragraphs after 0.6 s (`useChecks.ts`; answers for text typed meanwhile are dropped and redone). Clicking a mark opens a popover (suggestions or the grammar message and its fixes, Ignore, Add to dictionary). A Grammar button in the toolbar (English only, off at start; scripts check only action and dialogue).
- Checked in the real window (`e2e/spelling.mjs`): mark appears, popover suggests "garden", choosing it replaces the word and the mark goes.
- **Not done:** the step-through strips, "Style suggestions", a settings switch for spell-check, the spelling language choice (command exists, no UI until Settings in 4.3), grammar marks were not looked at in the real window.

## 2.6 Inspector: Document, Notes, Versions

- `shell/Inspector.tsx` with the three tabs. Document: status, label, rich synopsis (`editor/RichField.tsx`, the main editor's schema, autosaved), include/list/show-title switches, word target, words/pages/read time, created and edited dates. Notes: rich author's notes and the project's **Logline** (the old "Project compass" name is dropped here). Versions: take a named snapshot, list with Restore (latest marked). Looked at in a screenshot (`npm run shots write`): layout reads well.
- **Not done:** Compare (needs the diff view, step 3.8), Format (script/stage), picture list, "Research mentioned here" (needs the Research view), "Detailed statistics…" (3.9), spelling marks in these small fields, "1 pages" wording.

## 2.5 Find bar and replace (partly done)

- `search.find` now also returns each hit's document-wide `start`/`end`. `editor/find.ts` holds the matches as decorations (yellow, current one orange; they follow edits); `editor/FindBar.tsx`: Ctrl/Cmd+F, Ctrl/Cmd+H (with Replace), Case / Whole word / Regex, "n of m", Enter / Shift+Enter, Replace and Replace all as editor transactions (so Ctrl+Z undoes them, autosave saves them), Esc closes. Checked in the real window (`e2e/find.mjs`: 2 marks, replace all, saved).
- The e2e checks now select the page editor by `.ProseMirror[data-page]` (the inspector's small rich fields are also ProseMirror). Run them with Node 22 (`~/.nvm/versions/node/v22*/bin`), after `npm run tauri build -- --debug --no-bundle` (a plain `cargo build` makes a binary that waits for a dev server and shows nothing).
- **Not done:** `@` mentions, split view, search inside Paged view, "Replace" with regex capture groups (replaced literally), ⌘⇧F Search page (3.7).

## 3.1 Binder

- `shell/Binder.tsx`: New document / New folder buttons (into the selected folder, else beside the selected document, else the top of the Draft; scenes when the neighbour is a script), right-click menu (Open, New document, New folder, Move up/down, Take snapshot, Exclude/Include in compile, Delete), "(excluded)" marker, drag and drop (line before/after a row, outline on a folder, no drops into itself: `binder/drop.ts`, 3 tests), double-click opens the editor, "Nothing here yet" when empty. Delete asks first, then the status bar shows "Deleted · Undo" (`document.restore`).
- Checked in the real window (`e2e/binder.mjs`: New document adds a row, Move down from the menu moves it). Drag and drop itself was not driven by the test (WebKit's WebDriver does not do HTML5 drags), only its decision logic is unit-tested. Delete's confirm dialog was not clicked.
- **Not done:** "Create the first chapter" empty-state button, Collections entries (Corkboard / Research notes) and project kind label, hide-binder button, virtualised list, rename in place (titles are edited in the editor), keyboard move.

## 3.2 Corkboard, 3.3 Outline

- `document.list` rows now carry the plain-text `synopsis` (bindings regenerated). `views/manuscript.ts` picks the Draft's chapters/scenes/texts in binder order with their part name.
- Corkboard (`views/Corkboard.tsx`): cards grouped by part, title and synopsis edited in place (saved on leaving the field), kind/status/words footer, + New card, smaller/larger cards, drag a card onto another to place it before it (`document.move before`), click selects, double-click opens. Outline (`views/Outline.tsx`): Section / Label / Status / Length / Compile, filter Everything / Prose / Script, total words, row click selects, double-click opens. Both looked at in screenshots (`npm run shots corkboard|outline`).
- **Not done:** drag to reorder in the Outline, synopsis editing is plain text (rich formatting in a synopsis is flattened if edited on a card), card drag was not driven by a test (same WebKit limit as the binder).

## 3.4 Research

- `views/Research.tsx`: search, kind chips with counts, "{shown} of {total}", + New note, kind and source fields, the note body in the ordinary editor (so toolbar, spelling and find all work), attachments (Add file… through `research.attach`, × through `research.detach`), Delete note with confirmation. Checked in the real window (`e2e/research.mjs`: add, opens in editor, source saved) and a screenshot.
- Fixed on the way: the shell used to drop a just-created document's selection because the document list had not arrived yet; it now waits 0.6 s before falling back to the first chapter.
- **Not done:** the kinds Audio/Video/PDF/Document/Web page/File with their own field labels (the command knows six kinds), Paste clipping, open / show-in-folder for attachments, dropped files, "Mentioned in", `@` mentions. The Add file… dialog was not clicked by me.

## 3.5 Database

- New commands `item.get` (the item plus `appearances` and `linked_from`) and `item.delete`; `item.update` notes now also take a whole RichDocument. Catalogue, MCP (`get_item`, `delete_item`), AGENTS.md rows and a test added.
- `views/Database.tsx`: kind filter, tag chips, search over names and tags, + New item, Characters from scripts (`item.from_cues`, a status message), title, kind, eight colours, tags (comma separated), rich notes, Linked from, Appearances (click opens the document in Write), Delete with confirmation. Real-window check `e2e/database.mjs` (add, tags saved) and a screenshot.
- **Not done:** opening an appearance at its first place (needs the caret request; it opens the document), "used elsewhere" tag suggestions, the fixed formatting toolbar on item notes, `@` links, the preview step of Characters from scripts.

## 3.6 Search page

- `views/Search.tsx`: query with Case / Whole word / Regex, group chips (Manuscript, Front & back matter, Research, Database), part chips (Text, Synopsis, Notes), results grouped by document with "{total} results in {n} places", Replace all, Replace in this one, Replace on a single match (`search.replace` with `id`/`field`/`start`; the engine snapshots first). Clicking a result opens the document with the match selected (`ui.reveal`, consumed by the editor once its text has loaded). The top-bar field fills the page and Enter opens it; Ctrl/Cmd+Shift+F opens it. Real-window check `e2e/search.mjs`.
- **Not done:** results from research and the database open the page but do not select the match; "Replace" buttons were not clicked by a test; no results limit notice beyond the 1000 cap.

## 3.7 Project page

- `views/Project.tsx`: title, subtitle, author, genre, logline, contact, draft name and date (+ "Use today's date"), cover picture (Choose… / Remove through `project.set_cover`), words per day. Everything saves on leaving a field through `project.update`; `project.info` now types `contact`, `draft_label`, `draft_date`, `goals`. Real-window check `e2e/project.mjs` and a screenshot.
- **Not done:** the cover preview, "More goals and statistics…" (3.9), the Choose… dialog was not clicked.

## 3.8 Versions

- `views/Versions.tsx`: fourteen-day words chart, checkpoints (save with label, list, restore), snapshots of all documents with Compare (paragraph diff, per-change revert, restore). New command `project.checkpoints` (+ MCP `list_checkpoints`, AGENTS.md row, test).
- **Layout glitch fixed:** the shell's grid column sized itself to its content, so the whole window briefly grew ~66 px wider than the screen, then settled ("slowly contracts"). `.shell` now has `minmax(0, 1fr)` columns and `.body` `min-width: 0`. `e2e/resize.mjs` samples widths for 1.5 s and now shows no change.
- **Not done:** no real-window click test of save/restore/compare (screenshot only).

## Responsive layout

- Minimum window 900×600 (`tauri.conf.json`). Binder is capped at 30 % of the window (min 160 px), inspector at 28 %; below 1100 px wide the inspector hides, below 960 px the binder tops out at 220 px.
- `e2e/sizes.mjs` opens every page at 900×600, 1280×800 and 1920×1080 and fails if content is wider than the window or the centre is under 380 px. All pass.
- **Not done:** no way to bring the inspector back in a narrow window (a toggle button is needed); no check at high-DPI scaling; page-internal layouts (tables, compile settings) are only checked for overflow, not for looking good.

## 3.9 Statistics window

- `shell/StatsWindow.tsx` (+ `stats.module.css`): a modal opened by the **Statistics** button in the top bar (with a small daily-goal meter, hidden when the goal switch is off) or "More goals and statistics…" on the Project page. Tabs: Overview (encouragement, streaks, words per hour, today / week / 30 days / all-time table), Charts (30 days, weeks, hours of the day), Documents (per-document table), Writing style (`stats.analysis`, whole manuscript or one document), Goals & badges (four goals, meter and encouragement switches, progress bars, 14 badges). All from `stats.activity` / `stats.analysis`; goals save through `project.update`.
- Real-window check `e2e/stats.mjs` (every tab shows, a goal saves) plus screenshot `shots/tauri/stats.png`.
- **Activity recording:** `editor/activity.ts` (`ActivityTracker`, unit-tested) counts typing seconds (pauses up to 5 s), reading seconds (active within 10 s, not typing), words added (caret at paragraph end), edited and deleted; the editor sends it to `stats.record` every 30 s and when the document closes. Not yet checked in a real window beyond typing still saving; the 30 s send was not waited for.
- **Not done:** research and database notes are not tracked. Texts are in `tr()` but not yet in the language template (Phase 5).

## 4.1 Compile

- `views/Compile.tsx`: nine format cards (`export.formats`); per format, through `export.settings.get/update`: compile-as type, scope (whole draft or a folder/chapter), "each script as its own file", title page, table of contents (heading, entries), chapter and scene numbers, synopses, notes, hyperlinks (formats that carry them), notes placement (PDF), and for PDF/DOCX paper, font, size, line spacing, book margins, chapters on right-hand pages. Included/left-out document list with words and pages (`export.preview`). Destination folder with Browse, "Compile {format}" through `export.run`, written file paths listed.
- Real-window check `e2e/compile.mjs`: nine cards, Markdown compile into a chosen folder writes a real file. Screenshot `shots/tauri/compile.png`.
- **Not done:** header/footer editor, per-element type styles, cover picture, custom margins, custom paper size, body start page, Contents "place after", filename field, "open the file" after compile, subtree scope for a selected binder item (only folders/chapters in a list), the live paged preview (4.2). The PDF/EPUB/DOCX output itself was not inspected this step (the exporters are unchanged and covered by Rust tests).

## 4.2 Paged preview

- New command `export.layout` (+ MCP `page_layout`, AGENTS.md row, test): the same `pdf_layout` the PDF writer and the egui preview use, as JSON — page size, positioned text lines (segments with family/bold/italic/underline/strike, and the source document/paragraph/line), pictures as data URIs, jumps, sections. `document` gives one document's pages under its own manuscript type; `from`/`count` a range (max 80).
- `preview/PagePreview.tsx` draws a page as SVG (`PageView`, optional `onPick` per line with its source). Compile shows a Preview grid (first 6 pages, "Show more"); it follows the layout of the PDF settings, also for DOCX.
- Real-window check in `e2e/compile.mjs` (pages with text appear) and `shots/tauri/compile-preview.png`.
- **Not done:** the editor's Paged mode and Settings' style preview still to use `PageView`; clicking a line to open the paragraph is wired in the component but not used yet; text is placed per line (not per glyph), so widths can differ slightly from the PDF; no zoom.

## 4.5 Command desk

- `views/CommandDesk.tsx`: searchable list of all commands (`commands`), command box, JSON payload editor, Fill example, Run (the whole reply, ok or not, as formatted JSON; a bad payload says so), Clear. Uses a new `api.raw`.
- Real-window check `e2e/desk.mjs` (search narrows, Run shows the reply, Clear empties) and `shots/tauri/desk.png`.
- **Not done:** history of earlier runs; copy-reply button.

## 4.4 Import review

- `shell/ImportDialog.tsx`: File › Import… opens a review window. Pick a file (path box), choose how to read it, split option; it calls `document.import_preview` and lists the documents to be created (titles editable), found details and warnings, then "Add N documents" runs `document.import`. Check `e2e/import.mjs`.
- Bug found on the way: the binder's right-click menu and the File menu shared one CSS class, so the File menu drew at the bottom of the window. The context menu now has its own class.
- The binder e2e now uses Move up (a new document is last in its folder, so Move down cannot move it).
- **Not done:** remembering choices in `AppSettings.import`, target folder, add-cues option, style-mapping editor, native file filters.

## 4.3 Settings

- New Tauri commands (window-side, not agent commands, since they edit the writer's own `config.json`): `settings_get`, `settings_update` (partial change by key; unknown keys and wrong types are refused), `themes_user` (the writer's `themes` folder). Test in `bridge.rs`.
- `views/Settings.tsx` with three tabs. **Preferences:** spell-check on/off (the editor honours it), grammar style suggestions, spelling language, show binder / inspector (the panels really hide), interface text size (CSS zoom), automatic update check. **Appearance:** the 11 built-in themes plus the writer's theme files, painted as CSS variables (`state/settings.ts`, `theme/themes.ts`). Built-ins are generated from the egui palette (`DUMP_THEMES=tauri/src/theme/builtin-themes.json cargo test dump_builtin_themes`). **Styles:** the open project's element styles (`style.get` / `style.update`).
- Screenshot runs never write the config, so a change made there does not persist (the e2e still sees the first change).
- `e2e/settings.mjs`, shots `settings*.png`.
- **Not done:** new-project default styles (global) and Apply/Reset, live manuscript preview in Settings, theme colour editor/duplicate/import/export/delete, interface-language chooser and language file import/export (come with the translation step), "Check now" for updates, neighbouring-documents strip (not built yet).

## 4.2b Paged view in Write

- A "Paged" button in the top bar (Write page only) swaps the editor for the document's pages as the compile lays them out (`preview/PagedDocument.tsx`, `export.layout` with `document`), read-only, refreshed half a second after a change. Clicking a line returns to Continuous with the caret at that place (`ui.caretAt`, handled in `ProseEditor`). The choice is remembered in `paged_view` of the settings.
- Check: `e2e/paged.mjs`, `shots/tauri/paged-write.png`.
- **Not done:** more than 80 pages of one document, page numbers beside pages, page preview inside Settings.

## 5.2 Menus and shortcuts (first part)

- In-window menus (File, Edit, View, Help; `shell/Menus.tsx`, `FileMenu.tsx`) rather than native OS menus: they are testable in the real window and look the same everywhere. File gains Save checkpoint and Compile and export…; Edit has Search project, Take snapshot, Move document up/down; View has Statistics, Show binder/inspector, Focus mode and the page switchers; Help has the wiki link and About (with the version from `app_info`).
- Shortcuts: Ctrl/Cmd+N/O/S/Shift+S, Shift+F (search), Shift+E (compile), F11 focus mode, Esc leaves it. Focus mode hides both side panels and shows an "Exit focus · title · words" bar.
- Check: `e2e/menus.mjs`.
- **Not done:** Insert menu, Edit › Undo/Redo entries (the editor handles Ctrl+Z itself), Check for Updates (needs the updater plugin, step 5.5), Open/Export project zip, "Compile again with last settings", split view, quit and replace-project questions, crash recovery (5.4), first-launch language question (with translations).

## 5.4 Crash recovery

- `src-tauri/src/recovery.rs` is the egui shell's safety-copy module (same folder and format, with its tests); the Tauri app uses it through three window commands: `recovery_info`, `recovery_keep`, `recovery_answer` (restore / discard / later). The window calls `recovery_keep` every two minutes: it writes the copy while the project has unsaved changes and removes it when it has none; `project.save` also removes it.
- `shell/RecoveryDialog.tsx` asks at start-up: Bring it back / Discard it / Decide later (Esc = later). Restoring replaces the open project and tells every view (`project-changed`).
- Check: `e2e/recovery.mjs` (type, copy, kill the app, restart with the copy found, restore). `PORTMANTEAU_RECOVERY=1` lets a screenshot run look for copies; `XDG_CONFIG_HOME` points the test at a scratch settings folder.
- **Not done:** the quit and replace-project questions (closing the window with unsaved changes does not ask yet; the safety copy is the net), the copy written at quit.

## 5.5 Packaging (first part)

- Full icon set generated from `assets/icon/icon-1024.png` (`tauri icon`), bundle targets (deb, AppImage, NSIS, dmg) set in `tauri.conf.json` (bundling is switched on by the release workflow only; local builds keep `--no-bundle`), version 0.5.0.
- `.github/workflows/release-tauri.yml` (tags `tauri-v*`, draft release through `tauri-action`, pinned SHAs) and a `tauri` job in `ci.yml`. `docs/releasing.md` has a Tauri section.
- **Not verified:** neither workflow has run on GitHub; no installer was built locally (that needs AppImage/dpkg tools and was not requested).
- **Waiting for the owner:** the updater key pair (see `docs/releasing.md`); the in-app update check and install follow once it exists.

## 5.6 Documentation

- `README.md` has a short section on the `tauri` branch (how to build and run it). The wiki drafts in `docs/wiki-draft/` describe the finished product and stay as they are: they are published only at switch-over, and the screens are being matched to them.
- Known differences from those drafts today: menus are in the window (File, Edit, View, Help; no Insert menu yet); the Paged switch is a top-bar button; Settings has Preferences, Appearance and Styles tabs (no new-project defaults, theme editor or language files yet); no split view, pinned editor, neighbouring-document strips or Compile-again button yet. Each is listed under its step above and in `docs/tauri/parity.md`.

## 5.2b Zip, window title, close guard

- File › Open project zip… and Export project as zip… (`project.open_zip`, `project.pack`; unit-tested in `projectActions.test.ts`).
- The window title follows the project (a bullet while unsaved). Closing the window with unsaved changes asks Save / Don't save / Cancel (`api/dialogs.ts`, `onCloseRequested`); Save that fails keeps the window open.
- **Not verified in the real window:** the native close question and the zip pickers are system dialogs the e2e driver cannot click; they are covered by unit tests with fake dialogs only. The close guard needs a look by hand once.

## 2.5b `@` mentions

- `editor/mention.ts` (matching rules, as in the egui `mention.rs`, unit-tested) and `editor/MentionPopup.tsx`: in the main editor and in every rich field (synopsis, notes, research and database notes), `@` plus a name lists database items, research notes and manuscript documents; Up/Down, Enter/Tab choose, Esc closes. The choice becomes a link (`item:<id>` / `note:<id>`) — the link mark now allows those two schemes. Ctrl/Cmd+click on an `item:` link opens it on the Database page (`ui.itemToOpen`).
- Check: `e2e/mention.mjs`, `shots/tauri/mention.png`.
- **Not done:** "something that no longer exists" shown for broken links; the Database page's "Appearances"/"Linked from" lists already existed (3.5).

## 5.2c Starter pages for new novels

- `project.new` takes optional `starter_pages` (front, title, text, include); the catalogue, MCP `project_create` schema and AGENTS.md §7 are updated, with an API test. The New Project path in the window (`starterPages()` in `shell/projectActions.ts`) sends the four skeleton pages (Copyright, Dedication, Acknowledgements, About the author) for Novel and Mixed, as the egui app does. The texts go through `tr()`; their translations are part of the final translation step.
- Note: plain `npx vitest` needs Node 22 (`~/.nvm/versions/node/v22*/bin` first on PATH); under the system Node 18 three jsdom test files fail to load.

## 5.2d Insert menu

- `InsertMenu` in `shell/Menus.tsx`: New chapter (top of the Draft, opens in Write), New research note (opens Research), New character (opens it on the Database page). Checked in the real window by `e2e/menus.mjs`.
- Not done: Footnote and Image… (they need the editor's caret, so they belong with the editor toolbar work).
- Reminder for e2e: build with `npm run tauri build -- --debug --no-bundle` (a plain `cargo build` binary shows nothing), use Node 22, and never `pkill -f` inside a command line that mentions the same name (it kills the shell).

## 5.2e Compile again

- A "Compile" button in the top bar repeats the last export with the format chosen on the Compile page (`ui.compileFormat`, kept when you leave the page) and that format's saved settings and folder, then says "Compiled …" in the status bar. Checked in the real window (`e2e/compile.mjs` deletes the file, clicks it, finds the file again).

## 5.2f Edit › Undo / Redo

- Edit now starts with Undo and Redo for the Write page editor (`editor/active.ts` lets the menu reach it). They are greyed outside Write; they are not greyed when there is nothing to undo (the editor's own toolbar buttons are). Checked: the Edit menu lists them (`e2e/menus.mjs`).
- The egui app has no saved "last view or document", so there is nothing to port there; the last project and the zoom already persist.

## 5.2g Focus button in the editor header

- A "Focus" button sits right of the document title in Write (same as View › Focus mode / F11). Checked in the real window (`e2e/menus.mjs`).

## 5.2h Defaults for new projects

- Window commands `style_defaults_get` / `style_defaults_save` (bridge.rs; unit-tested). Settings › Styles has Save as defaults, Apply defaults to this project, Reset defaults; every new project applies the saved defaults after it is created.
- Only the per-element styles are carried (what the Styles tab edits); the egui app's named style-sheet entries are not edited in the new window yet. Saving defaults rebuilds the sheets from the element styles.
- Checked in the real window (`e2e/settings.mjs`); screenshot mode never writes the config, so that run only proves the buttons answer.

## 5.2i Theme editor

- Settings › Appearance: Duplicate, Import…, Export…, Delete (own themes only) and, for the writer's own themes, a name field and a colour picker for every colour (text field for the see-through ones). Colours repaint the window at once and are written to the theme's file after a 0.4 s pause. Built-in themes are edited by duplicating them.
- Window commands `theme_save/delete/import/export` (bridge.rs, unit-tested). Screenshot runs write nothing, so the e2e only proves the buttons exist; the file round trip is covered by the Rust test.
- Not ported: the egui hue/saturation/lightness sliders and the preview card.

## 5.2j Split view and pinned editor

- Write has a "Split view" button: a second editor (`shell/SidePane.tsx`, `ProseEditor side`) beside the first, with its own document picker (default "Same as the main editor"). Other pages have "Show Editor", which keeps the selected document's editor beside them (not beside Research, where the note itself is the editor). Checked in the real window (`e2e/split.mjs`, `shots/tauri/split.png`, `pinned.png`).
- Deliberate difference from egui: two web editors on one text would overwrite each other's saves, so when the split shows the same document as the main one it shows read-only pages (click a line to pick another document) instead of a second editor. The side editor ignores "go to this match" requests and does not take over the Edit › Undo target.
- The pane takes half of the space of the middle; no drag handle yet.

## 5.3 Accessibility pass (keyboard and names)

- A visible focus ring for every control (`:focus-visible` in `theme/tokens.css`).
- `e2e/a11y.mjs` visits all eleven pages in the real window: every visible button, field, select and tab has an accessible name (label, aria-label, title or text), and Tab walks through 25 distinct controls on the Write page. All passed without further changes.
- Not covered: screen-reader announcements for live messages (the status bar is `role=status`), the menus' arrow-key movement (Tab and Esc work), and dialogs other than the ones opened by hand. A real screen reader has not been tried.

## 6.1 Highlight

- New inline mark `Highlight` (core `InlineMark`), through every layer: editor mark (`editor/schema.ts`, toolbar **H**, Ctrl/Cmd+Shift+H), the Paged view (a yellow stroke under the text; SVG cannot paint a box behind a span), PDF (a yellow rectangle behind the words), DOCX (`w:highlight yellow`, also read on import), HTML/EPUB (`<mark>` with a stylesheet colour), Markdown (`<mark>`). Final Draft, Fountain and plain text have no such thing and leave it out. The egui editor shows it but has no button for it.
- Tests: `a_highlighted_phrase_is_marked_in_every_format_that_can_show_it` (PDF and DOCX also rendered and looked at), `e2e/highlight.mjs` in the real window.
- Next in phase 6, in order: inline border, paragraph border, drop cap, parallel text.

## 6.2 Inline border

- Inline mark `Border`: the **▢** toolbar button; PDF draws a thin rectangle round the words, DOCX `w:bdr`, HTML/EPUB `<span class="boxed">`, Markdown an inline-styled span. Final Draft, Fountain and plain text leave it out. The Paged view can only mark it with a line above and below the words (an SVG span cannot have a box); the PDF and Word render of the test document were looked at and show the box.
- Tests: the same cross-format test as highlight, `e2e/highlight.mjs` (also saved and reopened).
- Next: paragraph border, drop cap, parallel text.

## 6.3 Paragraph border

- `RichParagraph.border` (optional, left out of the saved file when off; the compact file writer in `compact.rs` writes it by hand). Editor: the **▣** toolbar button boxes the paragraph the caret is in. Paged view and PDF draw a rectangle per page the paragraph touches (`PdfPageLayout.boxes`, also in the `export.layout` JSON as `boxes`), so a box that crosses a page break closes on one page and reopens on the next. DOCX `w:pBdr` (read on import too), HTML/EPUB class `boxed-paragraph`, Markdown a quote block. Final Draft, Fountain and plain text leave it out; the egui editor ignores it.
- Tests: `a_bordered_paragraph_is_boxed_in_every_format_that_can_show_it`, `a_word_paragraph_with_a_border_comes_in_boxed`, a vitest round trip. Not looked at in a real Paged window or opened in Word this time.
- Next: drop cap, parallel text.


## 6.4 Drop cap

- `RichParagraph.drop_cap` (optional like `border`). Editor: the **Ꭺ** toolbar button (CSS `::first-letter`). PDF and Paged view: the first letter is taken out and set large over three lines, and those lines make room for it (`flow_prose_paragraph`); the letter and the first lines are kept together on a page. DOCX: Word's own framed drop-cap paragraph (`w:framePr w:dropCap`), not read back on import. HTML/EPUB: `::first-letter` on class `dropcap`. Markdown, Final Draft, Fountain and plain text leave it out.
- Tests: `a_drop_cap_is_set_large_in_the_pdf_and_marked_elsewhere`; the PDF render was looked at and is right. The Word render here (wordcraft) draws the letter oversized; real Word not checked.
- Also fixed (reported by the owner): the editor's caret jumped to the end of the text when the document was reloaded after an outside change; the reload now keeps the caret and scroll position. Cause is a best guess and not reproduced.
- Next: parallel text.

## 6.5 Parallel text

- `RichParagraph.parallel` (optional): the paragraph sits beside the one before it, in two columns. Only a pair is made (`content::prose_groups`); a third in a row, a picture or a paragraph that already has a partner stands alone. Editor: the Columns toolbar button (CSS float, so the caret and typing work as normal). PDF and Paged view: the left column is laid out, the cursor goes back, then the right column; the page continues below the taller one; if the left column runs onto a new page the pair is set one under the other. DOCX: a two-cell table without lines. HTML/EPUB: a flex `div.parallel`. Markdown: a two-column table. Final Draft, Fountain and plain text stack them.
- Tests: `parallel_paragraphs_are_set_side_by_side_in_every_format_that_can_show_it`; PDF and Word renders looked at. A pair that breaks across a page is the weak spot (not tested).
- Phase 6 is complete.

## 6.6 Toolbar icons and a style preview (owner requests)

- The formatting toolbar uses the same Solar icon set as the rail (names in `shell/icons.ts`) and the rail's colours (muted, accent when on). Settings > Styles now shows a live preview (two sample paragraphs on paper) above the fields, drawn from the element's font, size, spacing, indents and flags. The named paragraph styles (style-sheet editor) still have no editor, so no preview there either (see parity).
- `e2e/settings.mjs` failed once on "the body size is saved" and passed on two reruns; looks like a timing flake in typing a number right after the theme change.


## 7.1 Style sheets editor

- New commands `style.sheets`, `style.sheet` (margins), `style.add`, `style.edit` (look, next style, name), `style.remove` (API arms, catalogue, MCP tools, AGENTS.md rows, one test). A style sheet edit is carried into the element styles (`sync_element_styles_from_sheets`), so exports and the old element-style editor see it. Built-in styles can change look and next style but not name or removal; only styles you added can be renamed or removed (paragraphs that used a removed one fall back to the sheet's default).
- Settings > Styles is now sheet-driven: Writing mode, Style, New style, Name/Remove (added styles), Enter moves to, live preview, the look fields, and Page margins for script sheets. `e2e/settings.mjs` covers add, rename, next style, a margin, remove.
- Not done: the TV and stage sheets are edited here like the others, but the old per-element "Element" picker (title page styles etc.) is gone from this tab; those elements are edited in Compile.

**7.2** Settings > Styles preview is now one sample page showing every style of the chosen writing mode together (as the egui app's preview did), the selected style outlined. Each style gets sample words fitting its role (scene heading, character, dialogue, chapter heading…); page margins come from the sheet. It updates as numbers change. e2e `settings.mjs` checks it (14 styles in one mode, one selected). The sample wording goes through `tr()`; translations remain the last step.

**7.3** Layout pass requested by the owner. Settings > Styles and Compile now put the options on the left and the preview on the right (sticky, like Word's Print page); the format cards sit in the left column so the preview starts at the top. The inspector (right panel) now shows only in Write. The left rail order is Write, Search, Corkboard, Outline, Research, Database, Versions, Compile, Project, Settings; Command desk left the rail (still in the View menu and reachable with `PORTMANTEAU_VIEW=agent`). Insert > Footnote (Ctrl/Cmd+Alt+F) and Insert > Image… now drive the open editor's toolbar actions through a `pm-insert` window event (outside Write the menu says to open a chapter). e2e: `settings.mjs` fills fields with an input event instead of driver typing (the driver cut typing short after one key); `menus.mjs` checks the Footnote.

**7.4** Gap batch. Binder: project kind line, "Collections" entries (Corkboard, Research notes) and an empty state with "Create the first chapter". Research: the Source field is labelled by kind (Interview "Who, and when", Data "Dataset", Archive, Image "Credit", Place "Where"), "Paste clipping" makes a note from the clipboard text (first line names it; a lone web address becomes the source), files dropped on the window attach to the open note. Compile (paged formats): Margins (automatic or four custom values) and Headers, footers and page numbers (number on/off and style, first number, restart at body, different left/right and first pages, three-slot header/footer texts with {page} {pages} {title} {author} {chapter} {chapter_number}). e2e: binder, research, compile extended. Not done: Compile cover picture, per-format element styles, TOC placement; the "Mentioned in" list on research notes.

**7.5** Split view: the handle between the two pages resizes the second one (width remembered; default half and half). Spelling and grammar: the editor toolbar shows "N problems" with Previous/Next buttons that select the marked word and open its suggestions (Ignore lasts for the session). e2e `split.mjs` and `spelling.mjs` extended. Parity ticked for the binder tree, empty state, Collections, project kind, research kinds and clipping, and the spelling stepper.

### 7.6 Binder only in Write
The binder tree now shows only in Write (like the inspector), so other pages use the full width. The picture e2e waits for the picture instead of a fixed second; the settings e2e expects both panels in Write. Reminder: e2e needs `npm run tauri build -- --debug --no-bundle`, never a plain `cargo build`.

### 7.7 Compile: cover, Contents placement, type per format
Compile gets: an EPUB "Cover picture" switch with Choose cover… / Remove cover (the project cover, same command as the Project page); "Placed" under Table of contents (right after the title page, or after a front-matter document: `toc_after`); and a "Type for this format" card (`CompileStyles.tsx`) editing each element's font, size, spacing, indents, alignment and flags through `export.settings.update {styles}`, for PDF, EPUB, HTML and DOCX. Not built: a per-format cover of its own, "reset to base". e2e: `compile.mjs` saves a body size and a placement. The inspector's "Project compass" label is already "Logline" in the Tauri app.

### 7.8 Research "Mentioned in", placeholder, pictures list, session restore
- Research notes list the documents that link to them (`note:<id>`), found client-side by reading each document; clicking one opens it in Write. Attachment open / show-in-folder is still missing.
- An empty page shows "Begin at the beginning…" (TipTap Placeholder, main editor only). With nothing selected, Write says "Nothing open" with a New chapter button.
- The inspector's Document tab lists the pictures in the document.
- The last page and document are restored at start (`pm-session` in localStorage; skipped for test/screenshot runs via `StartOptions.shots`, and when PORTMANTEAU_VIEW/DOC are given). The last *project* is not reopened yet.
- Parity ticks were audited by grepping the source; items ticked [x] without a dedicated e2e: status bar, dirty tracking, hide-binder, Replace this match, style suggestions.
- picture.mjs re-sends its raw write if the editor missed the change event (the test bypasses the app's bookkeeping).

### 7.9 Neighbouring documents
A small Previous / Next strip floats at the foot of the page in Write (setting "Previous and next document at the foot of the page", on by default as in egui). Order is the binder's flat order, folders skipped. e2e: `settings.mjs`.

### 7.10 Translations (step 5.1)
- `tauri/src/i18n/index.ts` now reads the built-in French and Spanish files straight from `assets/languages/` (Vite JSON import) plus the writer's own files from the `languages` folder beside the settings (`languages_user` command). `tr()` looks the English text up; a text with no translation stays English.
- Settings › Preferences has an Interface language chooser (the whole shell restarts through the `key` on `App`), and Import a language file… / Export this language… / Export the template… (`language_import`, `language_export`; the template is every English text with an empty translation).
- First launch: when `language_chosen` is false the system language (`navigator.language`) is matched against the available languages and saved, once.
- The egui template test (`the_template…`) now also scans `tauri/src/**/*.{ts,tsx}`; 300 new texts got French and Spanish, plus notes in `context.json` for every single-word text. After changing a `tr()` text run `UPDATE_LANGUAGE_TEMPLATE=1 cargo test the_template`, then `cargo test i18n`, and add the French/Spanish lines.
- Not done: the welcome project is not translated in the Tauri app, "export welcome template/text", a language chooser on the very first screen (it follows the system silently), a test that every TS text has a French/Spanish line (gaps stay English). e2e: `language.mjs`.

### 7.11 Folder page
Selecting a folder in the binder shows its title, synopsis and a list of its contents (click to open, words each), or "Nothing here yet". e2e: `binder.mjs`. Parity ticks audited again; still open: toasts with an open-file action, Edit-menu extras, file association / path argument, import choices remembered, attachment open/show in folder, virtualised binder, welcome-project translation.

### 7.12 Toasts and Edit menu
- Notices now float bottom right (`shell/Toast.tsx`), fade after 5 s (8 s for errors, 12 s with a link), stay while the pointer is on them, close with ×. The compile notice carries the written file as a link that opens it (`openFile`, opener plugin `allow-open-path`, `shell/compiled.ts`). The status bar keeps only the saved/unsaved state, path, words and pages.
- Edit menu adds Cut, Copy, Paste, Select all, Find / Replace in this document and Link… (Write only).
- Gaps the owner moved to `docs/roadmap.md`: path argument / file association, remembered import choices, attachment open, virtualised binder (marked `[R]` in the parity list).

### 7.13 Security review fix, spelling follows language, strip above the page
- "Open the compiled file" no longer uses a broad opener permission: the `open_written_file` command (Rust) opens only an existing file with a manuscript extension (pdf, docx, epub, md, fdx, fountain, txt, html, htm, zip, rtf); the capability list is back to `opener:default`. A project therefore cannot make the link launch a program.
- Choosing French or Spanish also sets that spelling dictionary; choosing English moves a French/Spanish dictionary back to en_CA (`followWithSpelling`).
- A thin strip above the page shows status, live word count and pages (pages from `document.list`, refreshed 1.5 s after typing stops).
- Verified: `cargo test --workspace` (all pass), vitest 46, e2e language/picture/compile/menus.
- Parity list audited against the source: 15 more items ticked; the dev-aid variables moved to the roadmap.

### 7.14 About, inspector extras
About lists the features and links "support" and "GitHub" (opened through the checked http(s) opener); the inspector's Document tab has "Detailed statistics…" and its Notes tab "Research mentioned here" (notes linked by `note:<id>` or named by title, click opens it in Research). Looked at `compile.png` and `settings-styles.png`: options left, live preview right, sample page with the selected style outlined.

### 7.15 e2e runner
`npm run e2e` is now `e2e/all.mjs`: it runs every script and lists all failures instead of stopping at the first (the old `&&` chain had been hiding the scripts after a failure). The About dialog renders its content only while open (a hidden list made `ul` lookups in other checks match it). Full run: all checks pass. Remember: build with `npm run tauri build -- --debug --no-bundle` first.

### 7.16 Editor parity pass
- The welcome project is shown in the interface language (`welcome_localize`, and at start-up); an untouched welcome project is swapped when the language changes.
- Link dialog: Apply, Remove link, Open link, Cancel. A Ctrl/Cmd+click on a `note:` or `item:` link whose target is gone says so.
- Pasting one line with web addresses links them (`pasteLinks.ts`, tested).
- Picture bar: "Space around it" (padding). Note bar says it prints at the end of the chapter.
- Synopsis and author's notes fields (RichField) have a small formatting bar and are spell-checked with the marks and the suggestion popover (`useChecks` can read a plain `text`).
- Last project reopening was already done by the bridge (`remember`).

### 7.17 Inspector and Database parity
- Inspector Document tab: a **Format** select (Prose, Screenplay, Stage play, TV script, Note) changes the document's medium through `document.update`.
- Database: items show "Used elsewhere:" tag suggestions (tags used by other items); one click adds the tag.
- Full e2e passes (one unrelated flake on the Project page did not repeat).

### 7.18 Versions e2e and parity ticks
New `e2e/versions.mjs`: a snapshot taken in the inspector is marked "latest" and listed on the Versions page, the fourteen-day chart is present, a checkpoint saves, Compare opens the diff with Restore. Parity items backed by an e2e script (Versions, Project, Stats, Import, Settings, Compile preview/format cards) are ticked; the export has nine formats, not ten (parity text corrected). Still `[~]` because nothing checks them: per-change revert in the diff, Compile scope/flags, included-documents list, Database "Linked from"/"Appearances", Inspector document fields, "reset to base" per format (not built).

### 7.19 Compile scope e2e
New `e2e/compile-scope.mjs`: the included-documents list names documents with words; the Synopses and Chapter numbers flags save; "Compile as" Screenplay saves and brings up the script options; the scope offers the draft and folders. Compile "Compile as", scope, list and flags ticked.

### 7.20 Last partly done parity items
- Built: each format can have its own cover (`project.set_cover` with `format`), and "Reset this format to base style" (new `export.settings.reset`, MCP `reset_export_settings`). `project.info` now reports `cover_image`.
- Bugs the new checks found and fixed: the version comparison window showed no text at all (72 px tall); an added paragraph had no "Undo this change"; the picture bar closed after the first change; a database appearance opened the document but not the place it names.
- Added the French and Spanish lines that were missing for about 30 texts, and dropped two unused ones.
- New e2e: `inspector`, `database-links`, `stats-data`, plus more in `picture`, `versions`, `compile-scope`.

### 7.21 Owner's first UI notes (2026-12-08)

Toolbar: spelling and grammar are one panel beside the page; box text, box paragraph, drop cap
and the two-column button are gone (the model keeps `parallel`); dual dialogue shows only in
scripts. Focus mode, logo-only top bar, neighbouring documents as fading pages above and below,
independent Compile panes (destination first, no included list, placeholder for non-PDF),
scrolling lists in Versions, tag chips, research attachments as links, research editor without
page margins, one shared look for fields and buttons.

**Breaking:** `border` and `drop_cap` moved from paragraphs to `ElementStyle`
(`border_top/right/bottom/left`, `border_width`, `border_padding`, `drop_cap`); the boxed-text
mark is deleted; Word paragraph borders are no longer imported (a warning says so). Every
writer reads them from the style; the style audit covers borders. Settings › Styles and
Compile share `views/StyleFields.tsx`, which applies changes as you type.

Fixed on the way: a format with its own Compile settings kept a stale copy of the styles, so
later style changes never reached it (`ElementStyles::follow`, used by `style.edit` and
`style.update`); a drop cap no longer overlaps the paragraph after a short one. A drop cap on
a style applies to every paragraph of it, so it wants a style of its own for openings.

Not done: wiki drafts are not updated for this round (they still show the egui app; update at switch-over).

### 7.22 Compiled files live with the project (2026-12-08, owner)

Without a folder, `export.run` writes to `<project>/exports`; a relative folder is inside the
project. `save_folder_from` moves `exports/` back after rebuilding the package (it would
otherwise be deleted on save). An unsaved project asks for a folder.

## Where we stand (2026-12-08)

Branch `tauri`, nothing merged to `master`. Parity: 164 ticked, 5 on the roadmap (`[R]`),
1 open (software update dialog, needs the owner's signing key). Full e2e, Rust and
vitest pass.

**Now:** the owner tries the Tauri app on a copy of a real project. Fix what they report.

**Only on the owner's word:** Phase 7 switch-over (remove egui, Tauri becomes `portmanteau`,
rewrite `AGENTS.md`/`CLAUDE.md`, merge to `master`, publish the wiki). README and wiki stay
as they are until then.

**Not checked by anyone:** system file pickers, drop caps / boxed / two-column text in real
Word, screen reader behaviour, installers, GitHub workflows.

**Working reminders:** build for e2e with `npm run tauri build -- --debug --no-bundle`
(Node 22), then `npm run e2e` (about ten minutes; run it in the background).

## 2026-12-21: beta-reader rounds

Comments became records (author, date, replies, resolved, several per passage). Share with someone
writes a copy of chosen chapters; the copy opens in a comment-only view (desktop and browser); the
reader's comments file is checked and merged by `review.import`, which finds each passage again by its
quote and surroundings. Verified: Rust round-trip tests with two readers, `e2e/review-copy.mjs`
(desktop) and a full round in `e2e/web.mjs` (browser). Not verified: a round between two real people
and machines. The desktop reader still has to pick a folder when opening a zip.

## 2026-12-21: shared edits

A copy can be sent for editing (just the chapters' text, or the whole project). It opens as an ordinary
project with **Send changes back**. **Open what someone sent back** takes either a comments file or an
edited zip; edits are listed with `review.changes` and the ticked ones applied with `review.apply` after a
checkpoint. Text merges paragraph by paragraph; a paragraph both changed starts unticked. Turned-down
changes are not offered again. Verified: Rust merge tests, a full round in the browser (`e2e/web.mjs`).
Not verified: a round between two machines; the desktop file pickers. Limits: two edits to different
sentences of one paragraph count as a clash; a snapshot or setting they made does not travel.

## 2026-12-22: sharing by link

`relay/relay.php` holds encrypted copies and replies; `tauri/src/share/` encrypts (WebCrypto AES-GCM, key in
the link's fragment), talks to it and remembers links in the device's local storage. The relay folder also
serves the web app, so readers need one click. Off until a server address is entered. Verified: `e2e/links.mjs`
(writer, reader and co-writer in separate headless browsers against PHP's built-in server, including refusals
and stopping a link) and `e2e/links-desktop.mjs`. Not verified: a real host, Apache/nginx, https, a phone.
Not done: a password on top of the link.

## 2026-12-22: exchange between desktops, newer versions, "working on"

The desktop app opens a pasted link (**Open a shared link…**). The maker can put a newer copy behind the
same link, and each side of an editing link leaves an encrypted note of the chapter it is on
(`share/exchange.ts`, `shell/Exchange.tsx`). Verified in `e2e/links.mjs` and `e2e/links-desktop.mjs`.
Not verified: the desktop folder picker when a pasted link opens; two real computers. Limit: a newer
version is a new copy, not merged into the co-writer's old one.

## 2026-12-22: Word comments

DOCX export can carry comments and reply threads (`include_comments`, `portmanteau-export/src/docx_comments.rs`);
`review.import` takes a Word file and places its comments by the words they were on
(`portmanteau-import/src/docx_comments.rs`). Verified: a round trip in the Rust tests and `wordcraft-cli
inspect`. Not verified: Microsoft Word, LibreOffice or Google Docs opening it. Not done: tracked changes,
comments in script formats, comments on documents made by `document.import`.

## 2026-12-22: comment conversations persist per reader

A copy now holds that reader's earlier threads (matched by name across `ReviewRecord`s) and, with
`own_comments` or `whole`, the writer's. `ReviewRecord::sent` lists them; a return may only add to
those. Also fixed: a whole-project comment-only copy's replies to the writer's comments were dropped.

## 2026-12-22: built-in guide to sharing

`shell/SharingHelp.tsx` (opened through `state/help.ts`): Help › How sharing works, a button on every
sharing window (`Dialog`'s `help` prop) and in the reader's top bar. Its words go through `tr()`, so
it works offline in every interface language. Keep it in step with `docs/wiki-draft/Sharing-with-Others.md`.
Not yet seen in the built app.

## 2026-12-22: attachments come back with an edited copy

`review.apply` now keeps research attachments a co-writer added (new notes and existing ones) and copies
their files; an existing file is never replaced, and removals are not carried (merge.rs, lib.rs
`keep_new_attachments`).

## 2026-12-22: attachments optional, upload progress

`review.create` takes `attachments` (default true; whole-project copies). Link uploads use XMLHttpRequest for progress (`share/relay.ts`, `shell/UploadProgress.tsx`); replies sent back by a reader show no bar.

## 2026-12-22: security fixes before 0.7.0

A whole-project copy now takes only the pictures and attachments it shows or lists. A name in a Word file never becomes the writer (it is labelled "(Word)"). Returned changes spell out note text, web addresses and pictures, and say when only formatting differs.

## 2026-12-22: e-reader preview for EPUB

Compile > EPUB shows the book in a pretend e-reader (screens to turn, or scroll). New command
`export.ebook` (MCP `preview_ebook`) hands over the same XHTML pages and stylesheet the EPUB carries;
`preview/EbookPreview.tsx` draws them in a shadow root and pages them with CSS columns. Liberation
Mono joined the bundled interface fonts so scripts look as exported.

Script indents in an EPUB are now percentages of the text column, so dialogue no longer breaks into
fragments on a small screen. HTML keeps point values.

## Contents folder, one compile choice, printing and CSV

The main folder is now **Contents** (was Draft). No migration: an older project gets an empty
Contents folder and keeps "Draft" as an ordinary folder, to be moved in by hand.

Compile's "Compile as" and "Scope" became one **Include** choice. A choice holding both prose and
scripts writes a file per manuscript type. Research compiles only when chosen.

Outline, Corkboard and Database have **Print…** (a print-only sheet and the system print dialog) and
**Export CSV…** (`report.get`, MCP `export_report`). Checked by `e2e/report.mjs`; test runs open no
print dialog.

A new project opens on a first document in Contents. The interface sends a script's opening lines,
translated, as `project.new`'s `first_page`. `FADE IN:` keeps the English words in every language,
because the left alignment (editor and exports) looks for them. A folder of the writer's own is
renamed in the heading of its page.

## 2026-12-23: speed with long books, and automatic versions

See `docs/stress-testing.md` for the timings. Format change, no compatibility: checkpoints
now have `contents` and a `history/` folder, so checkpoints in older project files cannot
be read. The 60-snapshot and 30-checkpoint caps are gone; automatic versions thin with age
instead. Also fixed: restoring a checkpoint now really takes a checkpoint first (the
message already said so), and the inspector listed versions oldest first.
