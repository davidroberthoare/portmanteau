# AGENTS.md — working on Portmanteau

This is the single handoff file for the next developer and for AI coding agents
(`CLAUDE.md` only points here). It is kept under the standard uppercase name so
tooling finds it; a lowercase copy would collide on macOS and Windows. Read it
before changing anything: the product, the rules that are not negotiable, how
things are now, the architecture, the command surface, how to verify a change,
and the traps that have already caused bugs.

The owner is not a programmer: keep the app runnable at every commit and
explain changes in plain language.

Companion documents:

| File | What it answers |
| --- | --- |
| `README.md` | What the product is, how to run it, what works today |
| `docs/architecture.md` | Why the code is split the way it is |
| `docs/notes.md` | Running build log and the visual decisions behind the screens |
| `docs/roadmap.md` | Prioritised next work, with entry points |
| `docs/localization.md` | Interface languages: using, translating, adding text |
| `docs/tauri-migration.md` | The design decisions behind the React/Tauri interface |
| `docs/tauri/notes.md`, `docs/tauri/parity.md` | Build log and feature checklist of that interface |
| `docs/web-build.md` | The browser version |
| `docs/sharing-server.md` | The relay for sharing by link |
| `docs/releasing.md` | Releases and updates (read its last section, "The Tauri app") |
| `docs/stress-testing.md` | Making very large projects and timing the app on them |
| `docs/wiki-draft/` | Drafts of the GitHub wiki pages (the user documentation) |

---

## 1. The product in one paragraph

Portmanteau is a native, offline writing studio for novelists and playwrights
and screenwriters. It covers the core of Scrivener, Final Draft and WriterDuet:
a binder and outline, prose and screenplay editors, corkboard, research, idea
development, character sheets, story beats, version history, and compilation to
professional formats. It is built as a modular Rust workspace with a
command-driven core, an MCP server and a CLI. The interface is React and
TypeScript in a Tauri 2 shell (`tauri/`), and the same front end also runs in a
browser with the Rust core compiled to WebAssembly. The interface is a view onto
the command API, not a second implementation. The earlier egui interface
(`src/`) is retired but still in the repository (see §4).

The person who commissioned it cares about:

1. **Solo writing first** — long-form structure, prose and script formatting,
   research and idea development.
2. **Versioning** — named snapshots, whole-project checkpoints, comparison,
   restore, and an audit trail around export.
3. **Many real output formats** — PDF, EPUB, DOCX, Final Draft (FDX), Fountain,
   HTML, Markdown, plain text and a portable project bundle — each with
   front matter, back matter and page/type settings.
4. **Agent-testable internals** — every important action is a JSON command, also
   exposed through MCP, so a UI can be replaced or automated.
5. **Modular structure from day one** — new formats, commands, views and
   clients should be additive, not rewrites.
6. **Local-only for now** — no accounts, server, network transport, presence or
   live co-editing. Collaboration and shared review are future work and were
   explicitly deferred by the person.

The person is not a programmer. Keep the product runnable at every commit, keep
notes understandable to a non-coder, and never leave a half-wired screen.

---

## 2. Non-negotiable rules

Do not trade these away to make a build or a check pass.


- Rust core + Tauri 2 shell + React/TypeScript interface (`tauri/`), desktop first; the browser build must not make desktop worse. No network, accounts, telemetry, background daemons or long-running processes (never start dev servers/watchers; `npm run tauri dev` is for the owner). Exceptions: a dev server may be run for one bounded check (about 30 seconds, stopped by you, never at handoff; owner, 2026-12-06), and the update check and update download (owner, 2026-11-22), which talk only to GitHub, send nothing about the writer or projects, and can be switched off; and sharing by link (owner, 2026-12-21: collaboration roadmap), which talks only to a relay the writer set up and entered, sends only encrypted copies, and does nothing until then (`tauri/src/share/`, `relay/`, `docs/sharing-server.md`).
- Command layer is authoritative: new behaviour is a command (API arm + catalogue entry + MCP tool + AGENTS.md §7 table row + test) before or alongside UI. No domain logic in the interface, and it never touches project files itself.
- `npm run shots` must keep working; a blank PNG is a failure.
- New interface work goes in `tauri/`. Don't add features to the egui code in `src/`, but keep it building and its tests passing: CI runs them.
- Ask the owner before any `sudo` command or user-level toolchain install.
- **No backwards compatibility, ever, until the owner says otherwise.** The project has no users; any change may be breaking. Don't add migrations, aliases or compatibility shims.
- No collaboration features unless the owner asks.
- Don't run `cargo fmt` repo-wide; format only files you touched.
- Don't commit `target/`, `shots/`, `exports/`, `node_modules/` or build output under `tauri/`.
- **Every visible text goes through `tr()`.** Any new or changed user-facing text (menus, buttons, labels, messages, the welcome project in `sample.rs`; TypeScript in `tauri/src` as much as Rust) must use `tr("English")` / `trf(...)`, and the language template must be regenerated: `UPDATE_LANGUAGE_TEMPLATE=1 cargo test the_template`, then rebuild. Changing an English text changes its key, so update (or drop) its entry in `assets/languages/*.json` too, or the translation silently stops applying. Details in `docs/localization.md`.
- **Keep the docs in step.** Any new feature or major change must also be written up in the GitHub wiki (draft pages live in `docs/wiki-draft/`, pushed to the wiki repo) and, if it changes what the product is or how to run it, in `README.md`.
- Commit small and often, imperative messages. Commit only when asked.
- **Do not copy brand assets or long copyrighted text.** The demonstration
  project is original sample copy; keep it that way.
- **Edit only inside `app/`** (the parent folder holds tooling and evidence),
  except `notes/` in the parent.

---

## 3. Quick start

Node 22 (`tauri/.nvmrc`) and the Rust toolchain. Once: `cd app/tauri && npm ci`.

```sh
cd app/tauri
npm run tauri build -- --debug --no-bundle   # a runnable app
../target/debug/portmanteau-desktop          # opens a window; it stays open until closed
npm run typecheck
npm test                                     # Vitest
npm run shots                                # PNGs of the screens in app/shots/tauri/
npm run shots write                          # just one (names are in e2e/shots.mjs)
npm run e2e                                  # about ten minutes: run it in the background

cd app
cargo build --workspace
cargo test --workspace
cargo run -p portmanteau-cli -- commands
```

- A plain `cargo build` compiles the desktop crate, but that binary expects the
  dev server. Use `npm run tauri build` as above before running, `shots` or `e2e`.
- `shots` and `e2e` drive the debug app with `tauri-driver` and `WebKitWebDriver`.
- **`npm run e2e` kills any running `target/debug/portmanteau-desktop`, `tauri-driver`
  and `WebKitWebDriver`.** Check the owner is not using a debug build first.
- Dev aids for the app: `PORTMANTEAU_VIEW` (`write`, `search`, `corkboard`,
  `outline`, `research`, `database`, `history`, `compile`, `project`, `settings`,
  `agent`), `PORTMANTEAU_DOC` (part of a document title), `PORTMANTEAU_THEME`,
  `PORTMANTEAU_LANG`, `PORTMANTEAU_PROJECT` (a path, `welcome` or `demo`),
  `PORTMANTEAU_RECOVERY`, and `PORTMANTEAU_SHOTS=1`, which stops the run writing
  the writer's settings.
- Browser version: `scripts/build-web.sh <out-dir>` (`docs/web-build.md`).
- Export tests call `pdfinfo`/`pdffonts`/`pdftotext` (poppler) and skip if absent.

---

## 4. How things are now

This section supersedes anything older in this file or in `docs/`.

The React/Tauri app is the product (since 2026-12-14). Older documents
(`docs/architecture.md`, `docs/roadmap.md`, `docs/notes.md`,
`docs/localization.md`, `docs/release-and-updates-plan.md`) still describe egui
in places; trust the code and `docs/tauri/` over them for anything about the
interface.

**The egui code in `src/`** (the root `portmanteau` package) is retired. It is
still built and tested by CI, `release.yml` can build it by hand, and `src/i18n.rs`
holds the tests that check the translation files for **both** interfaces. Removing
it means moving those tests first, and waits for the owner.

- **Content model:** `RichDocument` (styled paragraphs, inline marks, pictures,
  notes) is shared by prose, scripts and long-form fields. Projects own editable
  style sheets.
- **Persistence:** a `.portmanteau` project folder of small files (rich text as
  `.rich.json`, written by `crates/portmanteau-api/src/compact.rs`), saved
  atomically. File names come from `portmanteau_core::slugify`.
- **Editor:** Tiptap/ProseMirror (`tauri/src/editor/`). `schema.ts` allows nothing
  the model cannot hold, and `convert.ts` maps between the two. A change to the
  model needs both, plus regenerated types. It saves through `document.update`
  600 ms after the last change. Undo history is per document and is lost when
  another document is opened. Tiptap's input rules turn typed `**bold**`,
  `*italic*` and `~~strike~~` into formatting.
- **Comments** are records on the document (`Document::comments`); text runs only
  carry their ids. Positions are characters over `RichDocument::editor_text()`.
- **Sharing** (`crates/portmanteau-api/src/review.rs`): a review copy is an ordinary
  project zip with `Project::review` set, built up from an empty project so new fields
  cannot leak. A comment-only copy is read-only in the core (`review::refusal`) and in
  the interface (`shell/ReviewShell.tsx`). Returned comments are a checked JSON file.
  An editable copy comes back as a zip: `merge.rs` compares the copy as sent
  (`reviews/<id>.json`), the project now and theirs; `shell/SentBack.tsx` shows the choice.
- **Lists, tables and checkboxes** do not exist in the model.
- **Looks:** the interface themes are in `tauri/src/theme/` (built-ins are dumped
  from `src/theme/palette.rs`); document styles reach the editor through the
  `style.css` command. Print previews stay white.
- **Languages:** `tr()` in `tauri/src/i18n/`, with French and Spanish read from
  `assets/languages/`; welcome-project texts are in `assets/welcome/`. Read
  `docs/localization.md` for the workflow.
- **Compile:** the writer picks what to include (`CompileScope`); each manuscript type
  in it (Prose/Screenplay/TV/Stage) is written as its own file. Page counts and paged previews come from the real layout
  (`export.layout`, `portmanteau_export::page_counts`).
- **Updates:** `tauri-plugin-updater`; see `docs/releasing.md`.

Next work is in `docs/roadmap.md` (its "Tauri app: later" section covers gaps left
after the switch) and in what the owner reports from using the app.

### Working style

Plan briefly, change small, run the checks in §9 and look at a shot of any screen
touched, and report what was verified versus unverified. Keep `docs/tauri/notes.md`
as the running build log and update `docs/roadmap.md` when priorities shift.

---

## 5. Repository map

```
app/
  Cargo.toml             workspace, the version number, and the retired egui package
  crates/
    portmanteau-core     model, compile plan, search, spelling, grammar; no UI or export code
    portmanteau-export   one module per output format over shared layout/web/content
    portmanteau-import   Fountain, FDX, DOCX, Markdown, plain text
    portmanteau-api      Workspace, the JSON command bus, persistence
    portmanteau-mcp      the MCP server
    portmanteau-cli      one command per run
    portmanteau-config   settings shared by the desktop shells
    portmanteau-web      the browser build's glue (wasm)
    portmanteau-update   the egui app's updater
  tauri/
    src/api/             the only code that knows about Tauri; types/ is generated
    src/shell/           top bar, rail, binder, inspector, menus, dialogs
    src/views/           the pages behind the rail
    src/editor/          the writing editor
    src/preview/         paged preview
    src/state/           Zustand stores (view state only)
    src/binder/, src/theme/, src/i18n/, src/web/
    src-tauri/           Rust shell: bridge.rs (commands), recovery.rs
    e2e/                 WebDriver checks and screenshots
  src/                   retired egui interface
  assets/                fonts, dictionaries, languages, welcome texts, icon
  web/site/              the introduction page for the browser version
  docs/
```

`portmanteau-core` <- `-export` / `-import` <- `-api` <- MCP, CLI, the Tauri
bridge and the web glue. The interface only holds view state and calls commands.

---

## 6. Domain model essentials

- **Project** — `schema`, identity, title details (subtitle, author, genre,
  logline, contact, draft label and date), `kind`, a flat list of `documents`,
  story-database `items`, `labels`, `checkpoints`, `activity`, `goals`,
  `export` settings and per-format `formats`, `styles` and `style_sheets`.
- **Document** — `id`, optional `parent`, integer `order`, `title`, `kind`,
  `medium`, `style_sheet_id`; `content`, `synopsis` and `notes` (each a
  `RichDocument`); `label`, `status`, export switches, `word_target`,
  `snapshots`, `pinned`, and `research` for research notes.
- **Hierarchy** — a flat list with `parent` + `order`, reconstructed by
  `children` and `ordered_documents`. Moving a document up/down swaps `order`
  with its neighbour; reparenting appends at the end of the target folder and
  refuses cycles.
- **Snapshot** — copy of one document's `content`, the writer's own or `auto`.
- **Checkpoint** — the whole project without snapshots. Its document texts are
  names into `Project::history`, which keeps each version once (`history/` on disk).
  `kind` `manual`/`milestone` is the writer's; anything else is automatic. A restore
  takes a checkpoint first and keeps current snapshots.
- **Automatic versions** (`core/src/history.rs`) — counted per document (snapshots)
  and per project (checkpoints) after each text edit made through the API. One made
  by the writing-day rule follows that day's edits; destructive commands freeze it
  (add new ones to the list in `execute`). Automatic ones thin with age; the
  writer's are never removed for them, and there is no cap.
- **Export settings** are model data, not screen state: format, paper size,
  font, type size, leading, front matter flags (title page, copyright,
  dedication, author's note, contents, chapter numbers), body/back matter flags
  (scene numbers, synopsis, notes, acknowledgements, author bio) and output path.

A project is a `.portmanteau` project folder (see §4); `project.json` is its
manifest. `schema` is currently `1`. There is no backwards compatibility: if you
remove or rename a field, mention it in `docs/notes.md`; old files may simply
break.

---

## 7. Command API

`Workspace::execute(command, payload)` always returns:

```json
{ "ok": true, "command": "document.get", "message": "Document", "data": { } }
```

The catalogue lives in `command_catalogue()` in `crates/portmanteau-api/src/lib.rs`.
`commands` returns it; the Command desk and MCP examples read the same source.
When you add a command, update **all** of these:

1. the match arm in `Workspace::execute`;
2. the catalogue entry;
3. an MCP tool in `crates/portmanteau-mcp/src/lib.rs` if agents should use it;
4. the command table in this file (§7; the README has none);
5. a test in `crates/portmanteau-api/src/lib.rs` when it has real logic.

| Command | Purpose | Example payload |
| --- | --- | --- |
| `project.info` | Summarise the open project | `{}` |
| `project.update` | Change the project's details: title, subtitle, author, genre, logline, contact (one line each), draft_label, draft_date (blank = today), labels (the list documents can be labelled with) and goals (daily_words, weekly_words, daily_minutes, weekly_minutes, show_meter, encouragement) | `{"author":"Ada Marlowe","contact":"Ada Marlowe\nada@example.com","draft_date":"14 March 2027"}` |
| `document.import_preview` | Read an import file without changing the project: the documents it would create, the paragraph styles it uses and their targets, the title-page details, warnings | `{"path":"/tmp/script.docx","split":true,"style_map":{"Quote":"style:body","Epigraph":"new:Epigraph"}}` (a target is `heading:N`, `title`, `style:<id>`, `new:<Name>` = add a style of that name to the project's style sheet, `auto`, `skip`) |
| `project.new` | Create a project; `starter_pages` (front, title, text, include) fill the Front and Back Matter folders. Contents gets one opening document: `first_page` {title, paragraphs:[{style, text}]} if given, else a blank one | `{"title":"...","kind":"Novel","starter_pages":[{"front":true,"title":"Copyright","text":"…","include":true}]}` |
| `project.open` | Open a project folder package | `{"path":"..."}` |
| `project.save` | Save the project to a folder package | `{"path":"..."}` |
| `project.pack` | Write the project (and its attachments) to one .zip file, for a backup or to send to someone | `{"path":"My Novel.portmanteau.zip"}` |
| `project.open_zip` | Unpack a project .zip into a new folder and open it | `{"path":"My Novel.portmanteau.zip","folder":"My Novel.portmanteau"}` |
| `project.set_cover` | Set the book's cover picture (a .png or .jpg; a saved project keeps its own copy) or clear it with an empty path. EPUB uses it unless that format names its own cover_image; `format` sets or clears only that format's picture | `{"path":"/path/to/cover.jpg","format":"EPUB"}` |
| `project.checkpoint` | Save a full version checkpoint | `{"label":"..."}` |
| `project.restore_checkpoint` | Restore a checkpoint | `{"id":"cp-..."}` |
| `checkpoint.diff` | Compare a checkpoint with the project now: documents added, removed or changed since, and with `document` the paragraph changes in one | `{"id":"cp-...","document":"doc-..."}` |
| `project.checkpoints` | List the version checkpoints, newest first | `{}` |
| `project.snapshots` | List document snapshots | `{}` |
| `snapshot.delete` | Delete one snapshot of a document | `{"document_id":"doc-...","id":"snap-..."}` |
| `checkpoint.delete` | Delete one checkpoint | `{"id":"cp-..."}` |
| `history.rules` | Read or change when automatic snapshots and checkpoints are taken: words changed, hours of writing, writing days (0 = off) and the history size to mention. Defaults: a snapshot every writing day, a checkpoint every seven | `{"snapshots":{"days":1},"checkpoints":{"days":7},"limit_mb":500}` |
| `history.info` | How many snapshots and checkpoints, their size, and whether over the limit | `{}` |
| `history.tidy` | Thin old automatic versions harder; never the writer's own. `preview` only counts | `{"preview":true}` |
| `document.list` | List every binder document | `{}` |
| `document.get` | Read one document | `{"id":"doc-..."}` |
| `document.create` | Add a document (a missing title stays empty and is shown as "Untitled chapter" etc.) | `{"parent":"doc-...","title":"...","kind":"Chapter","medium":"Prose"}` |
| `document.import` | Import a Fountain, FDX, DOCX or plain-text file as one or more documents (chapters split at headings, sections or chapter lines); returns warnings for anything not carried across | `{"path":"manuscript.docx","split":true}` |
| `document.update` | Change title, text, synopsis, `show_title`, `list_in_contents` or metadata. `content`, `synopsis` and `notes` also take a whole RichDocument (what the Tauri editor saves) | `{"id":"doc-...","text":"..."}` |
| `note.list` | List a prose document's footnotes/endnotes (number, place, text) | `{"id":"doc-..."}` |
| `note.add` | Add a note at a character position (`at`; omitted = the end); prints as an endnote at the end of its chapter | `{"id":"doc-...","at":120,"text":"…"}` |
| `note.update` | Change note N's text | `{"id":"doc-...","number":1,"text":"…"}` |
| `note.remove` | Remove note N | `{"id":"doc-...","number":1}` |
| `review.create` | Write a copy of chosen chapters (or with `whole`, the whole project) to a .zip for someone else; `can_edit` lets them change the text. A returning reader (same name) gets their comment threads back; `own_comments` adds the writer's; `attachments: false` leaves research files out of a whole-project copy. Built up from an empty project, never by deleting from a copy | `{"reader":"Sam","documents":["doc-..."],"path":"Novel-for-Sam.portmanteau.zip"}` |
| `review.return` | In a copy someone sent you: write what goes back (a comments file, or the edited copy) to `path`; with `as_data` return it as base64 (`review.create` takes `as_data` too) | `{"path":"Novel-comments-from-Sam.json"}` |
| `review.changes` | What a co-writer changed in the copy they sent back (`path` or `data`): text by paragraph, titles and other fields, new/deleted/moved chapters, database items; `conflict` where both changed it. Changes nothing | `{"path":"Novel-changes-from-Sam.zip"}` |
| `review.apply` | Apply the changes whose ids are in `accept`; the rest are turned down and not offered again. Takes a checkpoint | `{"path":"…","accept":["doc-…|text|0"]}` |
| `review.import` | Add a reader's comments file, or the comments of a Word file (`path` or base64 `data`); the file is checked first, the text is never changed, and a checkpoint is taken | `{"path":"Novel-comments-from-Sam.json"}` |
| `comment.list` | List a document's comments (notes on stretches of text, never printed) in reading order, detached ones last: the record plus `start`, `end`, `attached` and `passage` | `{"id":"doc-..."}` |
| `comment.add` | Comment on text; `start`/`end` are characters over the whole document, as `search.find` counts them | `{"id":"doc-...","start":120,"end":134,"text":"…"}` |
| `comment.update` | Change a comment's `text`, or `resolved` | `{"id":"doc-...","comment":"cmt-...","resolved":true}` |
| `comment.reply` | Reply to a comment | `{"id":"doc-...","comment":"cmt-...","text":"…"}` |
| `comment.delete` | Delete a comment (the text stays); a reader's one is remembered as dismissed | `{"id":"doc-...","comment":"cmt-..."}` |
| `document.split` | Start a new document at a paragraph: everything from paragraph N on moves into a new document right after this one (titled with that paragraph's text unless `title` is given); the original is snapshotted first | `{"id":"doc-...","paragraph":4}` |
| `document.merge` | Append a document to the one before it (same folder and medium) and remove it; the earlier one is snapshotted first, the removed document is returned | `{"id":"doc-..."}` |
| `document.delete` | Delete a document and its children; returns them as `removed` | `{"id":"doc-..."}` |
| `document.restore` | Put back documents a delete removed (research attachments are not restored) | `{"documents":[...]}` |
| `document.move` | Move a document up or down, to the end of a folder (`parent`), or to an exact spot: `parent` + `index` (0 = first), or `before` a sibling id. Folders cannot go into themselves | `{"id":"doc-...","direction":"up"}` or `{"id":"doc-...","parent":"doc-...","index":0}` or `{"id":"doc-...","before":"doc-..."}` |
| `document.snapshot` | Snapshot a document | `{"id":"doc-...","name":"..."}` |
| `snapshot.restore` | Restore a document snapshot | `{"document_id":"...","id":"snap-..."}` |
| `snapshot.diff` | Compare a snapshot with the current document, paragraph by paragraph; changed runs carry a `hunk` number | `{"document_id":"...","id":"snap-..."}` |
| `snapshot.revert` | Undo chosen changes (by number from `snapshot.diff`) so those paragraphs read as in the snapshot; the current text is snapshotted first | `{"document_id":"...","id":"snap-...","changes":[0,2]}` |
| `item.add` | Add a story-database item | `{"kind":"Character","title":"...","notes":"...","tags":["..."]}` |
| `image.add` | Copy a PNG or JPEG into the saved project and return the `ImageObject` (asset id, size in points) to place in a document with `document.update` | `{"path":"/path/to/picture.png","standalone":true,"width":324,"alt_text":"…","caption":"…"}` |
| `item.list` | List the story-database items, optionally one `kind` (what the editors use for character-name completion and `@` mentions) | `{"kind":"Character"}` |
| `item.from_cues` | Add database Characters for names in script character cues that have none yet (`preview` lists them; `documents` limits the scripts) | `{"preview":true}` |
| `item.get` | Read one story-database item with where it appears in the writing (`appearances`) and the items that link to it (`linked_from`) | `{"id":"item-..."}` |
| `item.delete` | Delete a story-database item | `{"id":"item-..."}` |
| `item.update` | Change a story-database item (`notes` take plain text or a whole RichDocument) | `{"id":"item-...","title":"...","tags":["..."]}` |
| `document.picture` | Change a picture's size, alignment (left/center/right), text wrapping, padding, caption or description, or remove it ("remove":true) | `{"id":"doc-...","paragraph":3,"width":200,"align":"right","wrap":true,"padding":12,"caption":"..."}` |
| `research.add` | Add a research note | `{"title":"...","body":"...","kind":"Interview","source":"..."}` |
| `research.list` | List research notes with their kind, source and attachments | `{}` |
| `research.update` | Change a research note's title, body, kind or source | `{"id":"doc-...","kind":"Data","source":"..."}` |
| `research.attach` | Copy a file into a research note's attachments (the project must be saved) | `{"id":"doc-...","path":"/path/to/file.pdf"}` |
| `research.detach` | Remove an attachment from a research note | `{"id":"doc-...","name":"file.pdf"}` |
| `research.delete` | Delete a research note and its attached files | `{"id":"doc-..."}` |
| `search.find` | Find text across documents, research and database notes (plain, whole-word or regex; filter by group and by field) | `{"query":"...","case_sensitive":false,"whole_word":false,"regex":false,"groups":["Manuscript","Research"],"fields":["Text","Synopsis","Notes"],"limit":200}` |
| `search.replace` | Replace every match, or just those in one document/item (id), one field of it (field) or one match (start); each changed document gets a snapshot first | `{"query":"...","replacement":"...","id":"doc-...","field":"Text","start":12}` |
| `report.get` | The `outline`, `corkboard` or `database` as columns, rows and CSV text; `ids` limits the rows, `headings` renames CSV columns, `path` writes the .csv file | `{"report":"outline","path":"/tmp/outline.csv"}` |
| `stats` | Word, page and session statistics | `{}` |
| `stats.activity` | Writing activity: time typing and reading, words added, edited and deleted by day, week, hour of day and document; goal progress, streaks and badges | `{}` |
| `grammar.check` | Grammar problems (and with `style`, style suggestions) in a document (`id`) or some `text`; English only (Harper). Each issue: paragraph, byte range within it, text, kind, message, replacement `fixes` | `{"id":"doc-...","style":false,"language":"en_GB"}` (`paragraphs` limits it to those paragraph numbers) |
| `spell.check` | Misspelled words (byte ranges within each paragraph's plain text) in a document (`id`) or some `text`; `paragraphs` limits it to those paragraph numbers; `language` overrides the current one | `{"id":"doc-...","paragraphs":[0,3]}` |
| `spell.suggest` | Suggested spellings for a word | `{"word":"gardn","limit":6}` |
| `spell.add` / `spell.ignore` | Add a word to the personal dictionary / ignore it in this project (saved with the project) | `{"word":"Hoverfly"}` |
| `spell.language` | Read or set the spelling language (en_CA, en_US, en_GB, fr_FR, es_ES) | `{"language":"en_GB"}` |
| `stats.analysis` | How the prose reads: sentence length, readability, dialogue share, -ly words, most-used words, echoed words; for one document (id) or the whole manuscript | `{"id":"doc-..."}` |
| `stats.record` | Note work done in an hour (YYYY-MM-DDTHH): typing_secs, reading_secs, added, edited, deleted, doc. The app calls this as the writer works | `{"hour":"2026-11-26T14","doc":"doc-...","typing_secs":120,"added":80}` |
| `script.parse` | Parse plain text into script blocks | `{"text":"INT. ..."}` |
| `export.layout` | The compiled manuscript as laid-out pages (positioned text lines with their source paragraph, pictures, page size) for a paged preview; `document` shows one document's pages, `from`/`count` a page range (max 80) | `{"format":"PDF","document":"doc-..."}` |
| `export.preview` | Preview a compile: included and skipped documents and how many files it writes; `scope` is everything, contents, scripts, prose, front, back, research or a document id | `{"scope":"contents"}` |
| `export.formats` | List supported output formats | `{}` |
| `export.ebook` | The EPUB's pages (XHTML bodies in reading order), stylesheet and cover, for the e-reader preview; writes nothing | `{}` |
| `export.settings.get` | Read the settings for one output format | `{"format":"PDF"}` |
| `export.settings.update` | Change the settings for one output format (paper, margins in points or "auto", header/footer, element styles, include flags, `toc_after` = id of the front-matter document the Contents follows, `toc_entries` = headings/titles/numbered) | `{"format":"PDF","margins":{"left":90,"right":54},"font_size":11.5}` |
| `export.settings.reset` | Drop one output format's own settings so it is seeded again from the project's base styles | `{"format":"PDF"}` |
| `style.get` | Read the project's per-element styles | `{}` |
| `style.sheets` | The project's style sheets: per writing mode the page margins and the named paragraph styles (id, name, look, next style) | `{}` |
| `style.sheet` | Change a style sheet's page margins | `{"sheet":"film-screenplay","margins":{"left":108}}` |
| `style.add` | Add a named paragraph style to a style sheet | `{"sheet":"prose","name":"Epigraph"}` |
| `style.edit` | Change a named paragraph style: `format` (font, size, leading, indents, before, after, align, flags, border_top/right/bottom/left, border_width, border_padding, drop_cap), `next_style` (what Enter moves to; null = repeat) or, for a style you added, `name` | `{"sheet":"prose","id":"epigraph","format":{"italic":true},"next_style":"body"}` |
| `style.remove` | Remove a style you added; paragraphs using it fall back to the sheet's default | `{"sheet":"prose","id":"epigraph"}` |
| `style.css` | The style sheet of a document (`id`) or by name (`sheet`) with CSS for the Tauri editor: one rule per paragraph style, scoped `.pm-editor p[data-style="…"]`, point values as `calc(N * var(--pt))`. Answers `{css, sheet}` | `{"id":"doc-..."}` |
| `style.update` | Change one or more per-element styles (font, size, leading, indents, before, after, align, uppercase, italic, bold, underline, strikethrough, border_top/right/bottom/left, border_width, border_padding, drop_cap) | `{"body":{"size":12,"font":"Georgia"},"dialogue":{"indent":80}}` |
| `export.run` | Export the manuscript | `{"format":"PDF","path":"exports","compile_type":"tv","scope":"scripts","each_separately":false}` |
| `commands` | This catalogue | `{}` |

Notes:

- Without a `path`, `export.run` writes into `<project>/exports` (saving keeps that folder); a
  relative path is inside the project folder. An unsaved project needs a folder.
- `export.run` accepts a folder path (no extension) and joins the standard
  filename, or a full file path. If the parent folder does not exist it is
  created. Export always writes an `export` checkpoint first.
- `document.update` with `text` re-parses blocks for script media.
- `document.move` without `parent`/`index`/`before` requires `direction` (`up` or `down`); with a
  `parent` alone it reparents to the end of that folder (`parent: null` = root); with `index`
  or `before` it lands at that exact spot (the binder's drag and drop uses this).
- `snapshot.diff` returns `added`, `removed`, word counts and `lines`, where each
  line has `kind` (`same` / `add` / `remove`), `text`, `old_line`, `new_line`.

### CLI

```sh
cargo run -p portmanteau-cli -- stats
cargo run -p portmanteau-cli -- document.list
cargo run -p portmanteau-cli -- document.move '{"id":"doc-…","direction":"up"}'
cargo run -p portmanteau-cli -- snapshot.diff '{"document_id":"doc-…","id":"snap-…"}'
cargo run -p portmanteau-cli -- export.run '{"format":"EPUB","path":"exports"}'
cargo run -p portmanteau-cli -- project.info --project /path/to/book.portmanteau
cargo run -p portmanteau-cli -- document.move '{"id":"doc-…","direction":"up"}' \
  --project /path/to/book.portmanteau --save
```

The CLI uses the demonstration project unless `--project` is passed. Mutating
commands are discarded when the process exits unless you add `--save`; export
commands write their own output regardless.

### MCP

`portmanteau-mcp` serves newline-delimited JSON-RPC over stdio. Tools (from
`tool_definitions()`): `project_info`, `set_cover`, `update_project_details`, `project_create`, `project_save`, `project_open`, `project_pack`, `project_open_zip`, `list_binder`, `read_document`, `create_document`, `import_preview`, `import_document`, `update_document`, `update_picture`, `list_notes`, `add_note`, `update_note`, `remove_note`, `delete_document`, `list_comments`, `add_comment`, `update_comment`, `reply_to_comment`, `delete_comment`, `create_review_copy`, `return_review_comments`, `import_review_comments`, `list_returned_changes`, `apply_returned_changes`, `split_document`, `merge_document`, `compare_checkpoint`, `restore_documents`, `move_document`, `snapshot_document`, `list_snapshots`, `restore_snapshot`, `compare_snapshot`, `revert_changes`, `checkpoint`, `search_project`, `replace_text`, `export_report`, `project_stats`, `writing_activity`, `analyze_writing`, `check_grammar`, `check_spelling`, `suggest_spelling`, `add_to_dictionary`, `parse_script`, `compile_preview`, `list_export_formats`, `export_manuscript`, `page_layout`, `preview_ebook`, `get_export_settings`, `update_export_settings`, `reset_export_settings`, `get_project_style`, `update_project_style`, `list_style_sheets`, `update_style_sheet`, `add_paragraph_style`, `edit_paragraph_style`, `remove_paragraph_style`, `add_item`, `list_items`, `store_image`, `characters_from_script`, `add_research_note`, `list_research`, `update_research_note`, `attach_research_file`, `restore_checkpoint`, `list_checkpoints`, `delete_snapshot`, `delete_checkpoint`, `version_rules`, `history_info`, `tidy_history`, `update_item`, `get_item`, `delete_item`, `delete_research_note`, `detach_research_file`, `list_commands`, `id`, `method`, `params`, `name`, `arguments`, `uri`.

Run it with `cargo run -p portmanteau-mcp` and speak JSON-RPC on stdin/stdout. It starts
with the demonstration project in memory; persistence happens through the
project save/open tools.

---

## 8. Interface conventions

- Components reach Rust only through `tauri/src/api/` (typed wrappers over one
  `execute` command). The browser build swaps the transport underneath, so never
  call Tauri from a view or the editor.
- Types in `tauri/src/api/types/` are generated; never edit them:
  `UPDATE_TS_BINDINGS=1 cargo test -p portmanteau-api --features ts --test ts_bindings`.
- Commands that change the project raise `project-changed` with a revision. A view
  reloads for changes made elsewhere (an agent, the CLI) and ignores its own.
- Zustand stores in `state/` hold view state. The project belongs to `Workspace`.
- Settings, themes and recovery are separate Tauri commands in `bridge.rs`. The
  browser build needs the matching change in `crates/portmanteau-web` or
  `tauri/src/web/`.
- Fonts are bundled (`tauri/public/fonts`); don't rely on system fonts. Icons are
  named once in `shell/icons.ts` (Solar, CC BY 4.0: keep the credit).

---

## 9. Verification checklist

Before every handoff, run what your change touches:

```sh
cd app && cargo build --workspace && cargo test --workspace
cd tauri && npm run typecheck && npm test
npm run tauri build -- --debug --no-bundle && npm run shots
```

Look at the PNGs in `shots/tauri/`. For behaviour in the window, run the relevant
`node e2e/<name>.mjs`, or all of them with `npm run e2e`. If you touched `src/`,
also run `./target/debug/portmanteau --screenshot shots/egui.png`.

For exports, make real files and check the bytes, not just the success flag:

```sh
./target/debug/portmanteau-cli export.run '{"format":"PDF","path":"/tmp/portmanteau-test"}'
file /tmp/portmanteau-test/*
```

To check output visually: `pdftoppm -png` and `pdftotext -bbox-layout` for PDF;
`ebook-convert` or headless `chromium` for EPUB and HTML; `wordcraft-cli`
(`render`, `info`, `inspect`, `convert --strict`) for DOCX, since LibreOffice
does not run here.

---

## 10. Recipes

### Add a command

1. Add the match arm in `crates/portmanteau-api/src/lib.rs`.
2. Add the catalogue entry at the bottom of that file.
3. Parse the payload; return `ApiResponse::err` with a human message on bad input.
4. Add an MCP tool definition and mapping if agents should use it.
5. Add a test using `Workspace::demo()`.
6. Add the row to the table in §7.
7. If the interface uses it, add a typed wrapper in `tauri/src/api/index.ts`.

### Add an export format

1. Add an `ExportKind` variant with its label, extension and description in
   `crates/portmanteau-core/src/model.rs`.
2. Add a writer module in `crates/portmanteau-export/src/` and dispatch to it in
   `lib.rs`.
3. A new front or back matter option goes in `ExportSettings`, the assembly code
   **and** `tauri/src/views/Compile*.tsx`.
4. Verify with a real export and note limits in `docs/notes.md`.

### Add a page

1. Add it to `VIEWS` in `tauri/src/state/ui.ts`, with its icon and label on the rail.
2. Create `tauri/src/views/<Name>.tsx` and show it from the shell.
3. Add a shot in `e2e/shots.mjs` and a check in `e2e/`.
4. Add it to the `PORTMANTEAU_VIEW` list in §3.

### Change a versioning rule

Versioning has three layers: editor undo, document snapshot, project checkpoint.
Export takes a checkpoint. Do not remove a layer without a replacement. Keep any
automatic history local and file-based, and make sure the command API can still
list, compare and restore it.

---

## 11. Known limits

- PDF/EPUB layout comes from the built-in engine, not a full typesetter.
- No accounts, live co-editing or automatic sync. Sharing is by files or links the writer
  sends; a review copy stops accidents, it is not copy protection.
- Installers are not signed with Apple or Microsoft certificates.
- In-app updates are not verified end to end until two real releases exist.

`docs/roadmap.md` has the rest.

---

## 12. Traps already paid for

- **`export.run` paths.** A folder path without an extension is resolved by the
  API; do not append a filename twice.
- **Formatting.** Do not run `cargo fmt` across the whole repository. Format only
  the files you changed.
- **Empty documents.** Bodies can be empty; diff, word counts and export must not
  panic.
- **Project files.** No backwards compatibility: a renamed field may simply break
  old files.
- **Background processes.** A process that does not exit fails the handoff.
- **Translation keys.** The English text is the key. After editing a `tr("…")`
  text, update `assets/languages/*.json` and regenerate the template.
- **Version numbers.** `tauri/src-tauri/tauri.conf.json` must match the workspace
  version in `Cargo.toml`.
- **Settings in tests.** Shot and test runs must not write the writer's settings.
- **Do not reintroduce collaboration without asking.**

---

## 13. Git

The repository root is `app/`; commit there.

```sh
cd app
git status
git add -A
git commit -m "Short imperative summary"
```

Keep commits coherent: a command and its UI together, docs with the behaviour
they describe, tests with the logic they cover. The build must compile at every
commit. Do not commit generated output (`target/`, `shots/`, `exports/`,
local project files).

---

## 14. First five things to do if you are picking this up cold

1. Read this file, then `README.md` and `docs/tauri/notes.md`.
2. Run the checks in §9 and look at the shots.
3. Run `cargo run -p portmanteau-cli -- commands` to see the command surface.
4. Open `tauri/src/shell/Shell.tsx`, `tauri/src/api/index.ts` and
   `tauri/src/editor/ProseEditor.tsx`.
5. Pick what matters to the owner from `docs/roadmap.md`, add the command first,
   then the interface, then the documentation and a test.
