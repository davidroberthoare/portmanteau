# Build notes

Running notes for the first version, in the order the work happened. These are
deliberately concrete: what was decided, why, and what was seen on screen.

## Starting point

The request asks for the core of Scrivener, Final Draft and WriterDuet, solo
first, with collaboration explicitly out of scope for now. The important words
are *novel*, *theatre*, *film*, *TV*, *idea development*, *research*,
*versioning*, *many export formats* and *front/back matter*.

The stack was fixed by the person and by the house pattern: Rust, egui/eframe,
a command API and an MCP layer under a replaceable UI.

The workspace already contained a substantial domain core, export engine,
command API, MCP server, CLI, binder, editor and inspector. The gaps were the
binary entry point, the screenshot path and eight of the nine workspaces. The
first build compiled but `main` only printed a line, so the visible product did
not yet exist.

## Decisions

**One document model, two media.** A document has prose text and script blocks;
the medium decides which is authoritative. This avoids separate prose and
screenplay types and makes conversion a single operation. It also means a scene
can be moved between a novel outline and a pilot without duplication.

**Flat binder, reconstructed tree.** Parent ids plus order integers make the
project JSON readable, allow fast filtering, and map cleanly onto a future
change log. The binder paints the tree from that flat list.

**Three version layers.** Undo for typing, named snapshots for a document,
whole-project checkpoints for milestones. Export takes a checkpoint first. A
writer should never have to wonder which version produced a PDF.

**The command bus is the product surface.** The UI calls `Workspace::execute`
for additions and compilation. The MCP server is a thin mapping over the same
commands. The Command desk is a first-class screen rather than a debug corner,
because the person explicitly wants agent development and testing.

**Compile choices are model data.** `ExportSettings` lives on the project, not
in the compile screen. Presets, the screen and the command API all read the same
struct, so a headless export and a button press cannot drift apart.

**Typography is bundled.** Liberation Serif/Sans/Mono are included for a stable
page-like editor. DejaVu Sans is included as a fallback for the small set of
marks used in the chrome (pilcrows, triangles, arrows); the first screenshot
showed missing-glyph boxes for those characters, which is exactly the kind of
thing a visual check catches.

## Build log

1. **Mapped the existing workspace.** Core model 931 lines, export 1518, API
   798, MCP 224, UI around 2.5k. Identified missing modules by following
   `app.rs` references: `ui::views` and a real `main`.
2. **Wired the shell.** Added `src/main.rs` with `--screenshot` and
   `--screenshot=...`, a 1440×930 window, theme install and eframe launch.
   Added `src/ui/mod.rs`, public snapshot/new-chapter doors, and the command
   desk selection state.
3. **Built Corkboard.** Manual card painting with label-coloured top rules,
   grouped by part, hover/selected states, word/status foot, and click-to-open.
4. **Built Outline.** Fixed header, alternating rows, manual columns, include
   checkboxes and target progress. First screenshot exposed the word count and
   percentage overprinting; removed the percentage and kept the bar.
5. **Built Research.** Sourcebook list plus note editor; title/kind/source/body
   flow into the linked research document. Added a “new note” path through the
   command bus.
6. **Built Develop.** Idea cards in a responsive grid, the spine strip, and an
   editable three-act beat sheet with add/tick. Beats are direct model edits;
   ideas go through `idea.add`.
7. **Built Characters.** Cast list with initials, colour-coded portraits, and
   want/need/flaw/arc/description fields. Appearances are computed by searching
   manuscript bodies for the character name.
8. **Built Versions.** Checkpoint composer, fourteen-day bar chart, checkpoint
   list with restore, and grouped snapshots with restore. Restoring a
   checkpoint revalidates the open document.
9. **Built Compile.** Ten format cards, output folder, page/type
   controls, front-matter and body/back-matter toggles, action panel, result
   card and preview list. Fixed the API so a folder path receives the standard
   filename instead of becoming a file with no extension.
10. **Built Command desk.** Searchable command list, editable name and JSON
    payload, run button, formatted JSON response and export-ready badge.
11. **Polished from screenshots.** Replaced full-width plus signs that rendered
    as boxes with ASCII `+`; added DejaVu fallback for `¶`, `▸` and the rest;
    drew the search magnifier with the painter; fixed the clipped session card;
    pluralised version counts; aligned agent defaults with the highlighted
    command; removed dead code and warnings.
12. **Verified exports.** Ran all ten formats through `portmanteau-cli` into a temp
    folder. Confirmed PDF magic bytes, EPUB and DOCX zip structure, FDX/XML,
    Fountain title page and project bundle.
13. **Rebuild check.** Passed: build, screenshot 2880×1860, populated start
    screen. Pictures stored under `checks/round-0/` by the checker.
14. **Closed the persistence loop.** The File menu now has Open, Save and Save
    As with a typed-path modal and `Ctrl/Cmd+O` / `Ctrl/Cmd+Shift+S`. A project
    saved from the app can be reopened, which is the minimum a writing tool owes
    its writer.
15. **Final visual pass.** Re-checked the writing desk and Compile screen after
    the persistence work; the compile path field gained a proper input frame so
    it reads as editable, and the compile header action now says “Open outline”
    rather than pretending to be a preview.
16. **Removed the collaboration scaffolding.** The person asked to skip
    collaboration entirely and keep the app local-only. Deleted the comment
    model, inspector tab, `comment.add` / `comment.resolve` commands and MCP
    tool, the unused `collaborator` field, the sample review comments, and the
    “collaboration-ready” copy. The project bundle is now described as a local
    archive, and the docs say plainly that there is no sync, account or server
    layer. Existing project files still load because serde ignores the removed
    fields.

17. **Made version comparison visible.** Added a line-level diff in the domain
    core (`text::diff_lines`), `snapshot.diff` on the command bus, an MCP tool,
    and a Compare version modal. The first version used a horizontal scroll and
    dark red/green strips on a paper background; the screenshot showed clipped
    prose and an inverted feel, so it now wraps long lines and uses pale paper
    tints with dark ink. The comparison is opened from a Compare button beside
    Restore in both the Versions screen and the inspector.
18. **Made binder order editable.** Added `document.move` (`direction` or
    `parent`), `Project::move_document` and `Project::reparent_document` with a
    cycle guard. The binder gained up/down header arrows, row context-menu
    items, and matching Edit-menu actions. Every path calls the same project
    method, so an agent and a click cannot disagree.
19. **Wrote the handoff.** Added `AGENTS.md` (rules, architecture, command
    table, conventions, recipes, limits, traps) and `docs/roadmap.md` (import,
    drag-and-drop, word-level revisions, layout, pickers, future collaboration,
    packaging). Only the uppercase `AGENTS.md` is kept; a lowercase `agents.md`
    would collide with it on case-insensitive file systems. Updated the README,
    architecture and this log to match the new commands and screens.
20. **Verified state.** `cargo build --workspace` and `cargo test --workspace`
    pass; the screenshot mode still writes a populated 2880×1860 window; the
    diff screen was reviewed directly with `PORTMANTEAU_DIFF=1`. Export paths
    were exercised again through `portmanteau-cli`.

21. **Moved projects to a folder package.** A project is now a `.portmanteau`
    directory instead of one JSON blob: `project.json` holds the binder
    structure and short metadata, and every long body is externalised.
    Documents are `documents/<nn>-<slug>-<id8>.md` (prose, verbatim) or
    `.fountain` (scripts); research lives in `research/`, named snapshots in
    `snapshots/<docid8>/`, checkpoint payloads in `checkpoints/<id>.json`, and
    `assets/` is reserved for future binaries. Filenames are derived from the
    record, never stored, so `portmanteau-core` stays free of filesystem knowledge.
    The `<id8>` suffix is the lookup key; the number and title slug are there
    for humans. Saves clear and rewrite the managed directories, so renaming
    or moving a document cannot leave an orphan file behind.
    Checkpoint *ordering* comes from the manifest array: the manifest keeps
    each checkpoint's id/label/created/kind/words with its payload emptied, and
    the full JSON (including payload) is read from `checkpoints/<id>.json` on
    load.
    Old `.portmanteau.json` files still open and still save as single files;
    new saves default to `~/Portmanteau/<slug>.portmanteau/`.
    Script bodies stay human-readable Fountain. Kinds Fountain cannot express
    directly — shot, stage direction and general — carry a boneyard comment
    (`/* @shot */`, `/* @stage */`, `/* @general */`) on the line before the
    block; boneyard is ignored by standard Fountain readers. The same mechanism
    covers ambiguity that Fountain's heuristics would otherwise lose: a scene
    heading without `INT.`/`EXT.`, an ALL-CAPS action line, a lone dialogue
    block, and any other typed block whose text would be reclassified. Ordinary
    prose-like action and standard slugs stay clean, and every one of the twelve
    element kinds round-trips exactly.

## Screen review notes

- The writing screen reads as a book page rather than a form. The paper surface,
  serif body and quiet chrome are doing most of that work.
- The binder needed its session card increased from 116 to 138 points; the
  seven-day streak line was being clipped by the status bar.
- The outline initially printed `328 w` and `13%` into the same pixels. The
  bar is the useful signal; the percentage was noise at this width.
- The agent header pill stretched into a tall green slab because it sat in a
  right-to-left layout with a tall left column. A plain label is calmer.
- Dialogue in the script editor is intentionally narrow and indented. At first
  glance it can look centred; it is the screenplay column doing its job.

## What is intentionally not here

- Collaboration in any form: no real-time co-writing, presence, accounts,
  shared review server, comments or network transport. The app is local-only;
  a future version could add file-based comments through version control, but
  nothing here depends on a server.
- Drag-and-drop binder reordering. One-step moves and reparenting exist on the
  command bus and in the binder menus; the drag gesture is still to come.
- Word-level changes, tracked changes and accept/reject hunks. A line-level
  comparison and restore exist; revisions are the next versioning step.
- Import of manuscripts: Fountain, Final Draft (FDX), Word (DOCX) and plain
  text are supported; the FDX style-mapping review dialog is still to come.
- Native file pickers. Paths are typed, and the default export folder works
  without one.
- Packaging installers for Windows/macOS. The code is cross-platform; the
  release pipeline is separate work.

## Handoff check for this build

- The cargo workspace now lives directly in `app/`, as the brief requires, and
  the desktop binary, five support crates, bundled fonts and documentation all
  build from there. Superseded prototype folders left over from an earlier
  layout were removed so there is one source tree, not two.
- `cargo build --workspace` and `cargo test --workspace` pass (49 tests across
  the core, export, API and MCP crates and the folder-format integration suite).
- The screenshot flag was exercised at the required size and every workspace
  was reviewed as a picture: writing, corkboard, outline, research, develop,
  database, versions, compare-version, compile and the command desk.
- All ten export formats were written through the CLI and checked as files:
  PDF (17 pages), EPUB, DOCX, FDX, Fountain, HTML, Markdown, RTF, plain text
  and the portable project bundle.

### PDF proofing fixes

The first exported PDF looked right in the app but was malformed underneath:
readers reported "Kid object is wrong type (stream)" and every other page came
out blank because page dictionaries and their content streams shared the same
object numbers. `build_pdf` now uses one explicit numbering plan (catalog,
page tree, four fonts, then page/content pairs), and a test walks the `/Kids`
list and proves every reference is a page dictionary with a separate stream.

Three layout faults were visible once the pages rendered:

- The contents page was printed before the front matter, so chapter numbers
  were two low; they now add the title page and the contents page themselves.
- The title page put the subtitle at the same baseline as the title.
- Long prose and screenplay lines ran past the page edge. Wrapping is now
  measured from the real content width, and script indents (character,
  parenthetical, dialogue, transition) are derived from that width too.

A mixed project — the demonstration novel with its television pilot and stage
play — now sets prose in Times and script sections in Courier within one PDF.
The screenplay branch does the same for a pure film, TV or theatre project.
- Nothing in this build depends on a network, an account or a background
  process. Collaboration remains future work and file-based by design.

## Open questions for the next conversation

1. Should compile use the built-in PDF typesetter longer, or delegate to
   LaTeX/HTML-to-PDF for professional book interior layout?
2. Which import formats matter most: Word manuscripts, Final Draft files,
   Fountain, or Scrivener projects?
3. Does the person want the version history to stay snapshot-based, or move to
   an automatic change log with diffs and branching?

## Round 2 — per-target compile settings and a base style

The first version had one `ExportSettings` shared by all ten formats, which
meant changing the EPUB type size silently restyled the PDF. Round 2 splits it:

- `Project.formats` is a small list of `ExportSettings`, keyed by `ExportKind`.
  `settings_for(kind)` returns the stored entry or seeds a new one;
  `set_settings(settings)` replaces or appends. Nothing is filled eagerly, so
  old manifests load with an empty list and old single-file `.json` projects
  still deserialise (the three new fields carry serde defaults).
- `Project.style` (`ProjectStyle`) is the project-wide base: separate prose and
  script font, size and leading. A novel seeds prose type; a film, TV or theatre
  project seeds script type. New formats start here, then diverge.
- The demonstration project now ships PDF, EPUB and FDX entries that differ, so
  the Compile screen has something real to switch between.

In the export engine, PDF honours `HeaderFooter`: page numbers can be Arabic or
lower/upper Roman, start at any number, sit in the header or footer, align
left/centre/right and be suppressed on the first page; an optional running
header repeats either custom text or the project title. Both are drawn in the
same content stream so the page-object plan is unchanged. EPUB honours
`cover_image`: a readable JPG/PNG is stored as `cover-image/cover.<ext>`,
declared with `properties="cover-image"`, referenced by `<meta name="cover">`
and shown by a first-in-spine `cover.xhtml`. A missing file is skipped rather
than failing the export. The other writers treat the header/footer settings as
no-ops.

Round 28b replaces the old `include_page_numbers` / `include_running_headers`
booleans with a nested `HeaderFooter`. `export.run` and
`export.settings.update` accept `{"header_footer":{...}}` and merge only the
fields supplied, so a caller can change the format and start number without
resetting placement. `HeaderFooter` carries its own serde default, so older
project files missing the key load with page numbers on and running headers
off. The Compile panel drops the redundant global type-size/leading controls;
paper size stays for PDF, DOCX and RTF.

Four commands join the surface: `export.settings.get`,
`export.settings.update`, `style.get` and `style.update`, with matching MCP
tools `get_export_settings`, `update_export_settings`, `get_project_style` and
`update_project_style`; `project_open` was added alongside the corrected
folder-package description for `project_save`. The Compile screen now loads the
selected format's settings, persists edits back to `formats`, and offers a
"Reset this format to base style" button plus the base-style editor.

Save As now treats an extensionless name as a folder package (`MyBook` becomes
`MyBook.portmanteau/`) instead of inventing a legacy `.json` file. Opening and
saving still round-trip through the Round 1 folder format.

## Round 3 — font family reaches the page, and formats fail loudly

`settings.font` used to be stored and passed around but never read: every
writer hardcoded its family. Round 3 wires it in.

- **PDF** maps the family to a base-14 font with `pdf_font`: Courier for
  names containing "courier" or "mono", Helvetica for "sans"/"helvetica"/
  "arial", and Times otherwise (with a `-Bold` companion). The prose font
  objects use that mapping; screenplay lines keep Courier. The page-object
  plan and `/Kids` numbering are unchanged.
- **EPUB** builds `style.css` from the setting, so the body becomes
  `font-family: "<font>", serif`. Script element classes stay monospace.
- **HTML**, **DOCX** and **RTF** use the same family in their inline CSS,
  `styles.xml`/`rFonts` and `\fonttbl`; DOCX script paragraphs stay Courier.
- Fountain, FDX, TXT and Markdown have no font concept, so they are untouched.

`export.run`, `export.settings.get` and `export.settings.update` now reject a
`format` key they cannot parse with `Unknown format: <value>` instead of
silently falling back to the project's current kind. `export.settings.get` and
`update` also require a format rather than guessing one.

## Round 4 — safety fixes around persistence and storage Fountain

- **Path traversal.** `storage.rs` now derives every id-based filename through
  `safe_component`, which keeps only ASCII alphanumerics and `-` (an empty
  result becomes `x`). Alongside `id8`, this cleans `document_name`,
  `research_name`, snapshot stems, snapshot doc directories and the checkpoint
  filename used by both save and load, so a hostile `project.json` cannot make
  a save write outside the package.
- **Atomic folder save.** `save_folder` builds the whole package in a fresh
  sibling temporary directory (`.<name>.tmp-<pid>-<nanos>`), renames the
  existing package to `.<name>.bak-…`, then renames the temporary into place
  and removes the backup. A failure at any step cleans up the temporary and
  restores the backup, so an interrupted save leaves the previous project
  intact. `load_folder` still reads only `dir`; leftover temp/backup siblings
  are ignored.
- **Finite numeric settings.** `export.settings.update`, `style.update` and the
  `export.run` override path parse `font_size`/`prose_size`/`script_size`
  against 4.0–72.0 and `line_spacing`/`prose_leading`/`script_leading` against
  0.5–3.0. A value such as `1e39` now returns a clear error instead of storing
  f32 infinity, which `serde_json` writes as `null` and which used to make the
  project impossible to reopen.
- **Explicit storage Fountain.** `to_storage_fountain` now writes a boneyard
  marker before every block, and an empty block is just its marker line.
  `parse_fountain` resolves a block's kind from that marker first (falling back
  to the old heuristics only when no marker is present), and emits an empty
  block when two markers arrive without body text. This fixes lowercase action
  text after a character cue being read as dialogue, and empty blocks being
  dropped, while old saved packages still load.

## Round 6 — folder-only projects and a single Draft binder root

- **`.json` files are no longer projects.** `Workspace::open` accepts only a
  folder package; any other path (including an old `.json` file) returns
  `Not a Portmanteau project (expected a .portmanteau folder)`. `Workspace::save`
  always writes a folder package, so `project.open`/`project.save` and their
  catalogue descriptions now say "folder package".
- **Binder root is `Draft`.** `Project::ensure_folders` seeds Draft, Research,
  Front Matter and Back Matter. The demonstration project no longer creates a
  separate `Script Lab` folder: `Cold Harbor · Pilot` and `The Lamp Room · One
  act` sit alongside the novel chapters under Draft. `document.create` defaults
  to the Draft folder.
- The `manuscript_documents()` export filter still keys off the `Research`
  folder title, which is unchanged.

## Round 7 — UI cleanup: Draft everywhere, folders in the binder, fewer nav buttons

- **Draft, not Manuscript.** The remaining UI paths that looked up the old
  `Manuscript` folder now look up `Draft`, and the compile/corkboard fallback
  labels say "Draft". The `Script Lab` title check is gone; a new document's
  medium now follows the project kind (Film/Television/Theatre → screenplay,
  otherwise prose).
- **Folders are first-class in the binder.** The header has a `▣ +` button next
  to `+`, row context menus offer "New folder", and `Action::NewFolder` resolves
  a parent the same way "New document" does (given parent → selected folder →
  selected document's parent → root). Folders are created as `DocKind::Folder`
  with a Prose medium.
- **Scattered navigation removed.** Buttons that only switched screens
  (corkboard in the editor/binder, outline on Compile, corkboard on Outline,
  research and version history in the inspector) are gone; the left rail and the
  View menu remain the way to change workspace.
- **Script margin type labels removed.** The per-block gutter no longer draws
  the element short name or cycles its type on click. Scene numbers still show,
  and the element-kind button row above the script still sets the type.

## Round 8 — per-element project styles

- **One style per element.** `ProjectStyle` (prose/script font, size, leading)
  is replaced by `ElementStyles`, fifteen `ElementStyle` records covering the
  title page, chapter heading, body, and every screenplay element. Each record
  carries `font`, `size`, `leading`, `indent`, `before` and `after`.
- **Project field renamed.** `Project.style` is now `Project.styles`. It keeps
  `#[serde(default)]`; older project folders that still carry the removed
  `style` key load with default element styles because serde ignores the old
  field.
- **Nested command payloads.** `style.update` now takes nested objects:
  `{"body":{"size":12,"font":"Georgia"},"dialogue":{"indent":80}}`. Numeric
  values are still range-checked before anything is stored.
- **Compile screen.** The old two-row base-style editor is now a scrollable
  list of elements with font, size, leading and indent. “Reset this format to
  base style” seeds from `body` for prose projects and `action` for script
  projects, matching `settings_for`.

## Round 9 — global Settings workspace

- **A tenth workspace.** A separate Settings workspace sat at the end of the
  rail. It edited the global `AppSettings` instead of the open project. It was
  later folded into the Compile screen's Display tab (Round 26b).
- **Config file.** Defaults are stored as pretty JSON at
  `$XDG_CONFIG_HOME/portmanteau/config.json`, falling back to
  `$HOME/.config/portmanteau/config.json`, then `./portmanteau-config.json`.
  A missing or malformed file quietly loads the built-in `ElementStyles`.
- **One editor, two owners.** The per-element style rows moved out of Compile
  into `views::element_styles_editor`. Compile uses it for
  `project.styles`; Settings uses it for `app.settings.styles`.
- **Defaults flow.** "Save defaults" writes the config file, "Apply to current
  project" copies the global styles into `project.styles` and marks the project
  dirty, and "Reset defaults" restores the built-in styles. Creating a new
  project copies the global defaults into it; the demonstration project keeps
  its own styles.

## Round 10a — per-format element styles

Each output format now carries its own `ElementStyles` inside `ExportSettings`.
A format that has never been configured is seeded from `project.styles`, so PDF
and EPUB can diverge without touching the project-wide base. `export.settings.get`
returns the stored styles and `export.settings.update` accepts a nested `styles`
object (`{"body":{"size":15}}`), merged element by element with the same numeric
limits as `style.update`. The Compile screen's element editor now edits the
selected format's draft; the reset button re-seeds it from the project base.
The Settings workspace still owns the project-wide defaults. Export writers are
not yet reading these per-format styles — that is the next round.

## Round 10b — writers read the per-format styles

PDF, EPUB and HTML now take their type from `ExportSettings.styles`, not from the
old `settings.font`/`font_size`/`line_spacing` copies. PDF uses
`styles.body.font` for the prose face (F1/F2), `styles.body.size`/`.leading` for
prose lines, the title-page sizes for the title block, `chapter_heading.size`,
`.before` and `.after` for chapter openings, and each screenplay element's
`size`/`indent` for script lines. EPUB and HTML build their CSS from the same
element styles, including script font families and indents. DOCX and RTF still
read `settings.font`; they are unchanged. `settings.font` remains the seeded
copy used by those writers and by previews.

## Round 11 — Continuous vs Paged view

The Write toolbar now carries a small **Continuous / Paged** segmented control.
Continuous is the existing editable paper. Paged is a deliberate read-only
print preview: the document is split into discrete paper pages using the active
export target's `PaperSize`, `styles.body` size/leading and the same 54/44/34
inner margins as the continuous paper. It is the first version of page view;
editing across pages is future work.

Page breaks are estimates, in the spirit of Scrivener's page view. Prose is
split on blank lines, each paragraph is word-wrapped with a `size * 0.5`
character-width estimate, and lines are packed into the page's text height.
Scripts are counted at roughly 55 typed lines per page, with each block's
wrapped height and dialogue spacing accounted for. The prose paper width is the
format's paper width in millimetres scaled by 3 (A5 is about 444 × 630 egui
points), which keeps the preview readable without a real typesetter. Script
pages keep the paper width but grow tall enough for 55 lines.

Paged mode shows the document title at the top of the first page, left-aligned
prose, indented script elements, transitions on the right, and a centred page
number in each footer. The toolbar shows “Page N of M” for the page at the top
of the preview and the medium switcher is hidden because the preview is
read-only. The hint above the pages says "Read-only page preview — switch to
Continuous to edit". Limits: line lengths are estimated rather than measured by
the font engine, paged mode is not editable, and running headers are not drawn.

## Round 12 — offline spell-checking

The editors now share a small pure-Rust checker in
`crates/portmanteau-core/src/spell.rs`. It keeps a `HashSet<String>` built at
start-up from `assets/words.txt` (about 104,000 entries, trimmed and
lowercased). No Hunspell, network or new crate is involved.

Tokenising splits on anything that is not alphabetic but keeps internal
apostrophes and hyphens, so `don't` and `well-known` stay one token. Tokens with
no letters or a single letter are skipped, and repeated words are only reported
once, in first-seen order. `check_word` strips edge punctuation, accepts a
possessive when its stem is known (`cat's` -> `cat`), and accepts a plain plural
when its stem is known. Suggestions compute Levenshtein distance against the
whole dictionary, keep candidates within distance two, then sort by distance and
alphabetically and take the requested limit.

The Write toolbar shows `Spelling · N` when the selected document has
misspellings (`Spelling` when it does not). Clicking it opens a strip directly
below the toolbar and above the paper. Each misspelled word is a collapsible
row with its top three suggestions; clicking a suggestion replaces that token in
`text` or in the script `blocks` after the draw pass, following the borrow-safe
view pattern. A word with no close matches shows `(no suggestions)`. The
replace is case-insensitive and preserves a leading capital. Spell-checking can
be switched off with the new "Spell-checking in editors" checkbox in Settings;
the preference lives in the global `AppSettings`.

Limits: the suggestions scan the whole word list per open row and there is no
personal dictionary or "ignore" list yet. Hyphenated compounds are checked as a
single word, so a compound that is absent from the bundled list is reported even
when both halves are known.

## Round 13 — folders are containers

Folders still use `Document` with `kind == DocKind::Folder` in the model, but the
Write view no longer treats them as editable text. Selecting a folder now opens
a small folder panel instead of the paper or script surface: an editable name,
an editable synopsis, a clickable list of the documents inside (kind glyph,
title and word count for non-folders), and the quiet hint "Folders group
documents. Add content with the + button in the binder." The script/prose
toolbar (Snapshot, Focus, medium switcher, Continuous/Paged) is not drawn for a
folder. Name and synopsis edits are read into owned strings and applied through
`document_mut` after the draw pass, matching the borrow-safe view pattern.

Two smaller guards came with it: the binder no longer paints a word count on a
folder row (its kind glyph already says what it is), and "Take snapshot" is
absent from a folder's row context menu. The binder action handler also refuses
a folder snapshot defensively. No domain or command changes were needed.

## Round 14 — Word-like paragraph styles and a compact style editor

`ElementStyle` gained `first_line_indent`, `right_indent` and `align` (Left,
Center, Right, Justify). All three use `#[serde(default)]`, so projects saved
before the change still load: the first two default to 0 pt and alignment to
Left. The built-in body style now carries a 14 pt first-line indent, the usual
novel convention. `style.update` and `export.settings.update` accept the new
fields; `align` is parsed case-insensitively and an unknown word returns a clear
error instead of silently changing the style.

The PDF prose path now lays each line out inside the left indent/right indent
box: Left and Justify start at the left edge, Center is centred and Right ends at
the right edge. The first line of every paragraph adds `first_line_indent`, and
chapter headings honour their own alignment, so a centred heading is possible.
Script elements keep their fixed columns. EPUB and HTML CSS emit the same values
as `text-align` and `text-indent: <n>pt`, plus `margin-left`/`margin-right` from
the left and right indents. The old `.front p { text-indent: 0 }` rule was
removed because every XHTML body carries the `front` class, which would have
cancelled the new indent for all prose; only `p.first` opts out now.

The shared Compile/Settings editor is grouped into three collapsible sections
(Title page, Prose, Script). Each header carries a one-line summary such as
"Body — Liberation Serif · 11 pt · 1.4×". Font is a dropdown of bundled and
common families with the current custom value kept visible; each row shows size,
leading and alignment on the first line and the five spacing/indent values on
the second. Rows still edit an owned clone and write back after the draw pass.

## Round 15 — live formatting preview and custom styles

The Settings screen now opens with a **Live preview** panel. A dropdown picks
any built-in element or a writer-defined custom style, and the paper-coloured
frame below shows the standard sample copy in that element's current style.
The preview applies the chosen family through `family_for_font` (mono, sans or
serif based on the name), the point size, line spacing from `leading`, paragraph
alignment (Justify is drawn as Left), left and first-line indentation (the first
line of each paragraph gets the extra offset), right indentation, and the
before/after spacing. Spacing values are rounded to whole pixels so egui's
debug build does not paint its fractional-coordinate warning. The caption says
plainly that this is an on-screen approximation: the compiled page is the
source of truth and line breaking or page margins may differ.

`ElementStyles` gained a `custom: Vec<CustomStyle>` field, where each
`CustomStyle` holds a display name and an ordinary `ElementStyle`. The field is
`#[serde(default)]`, so global config files, project manifests and per-format
settings written before this round still load with an empty list. Because
`ElementStyles` is embedded in all three places, custom styles persist
everywhere and "Apply to current project" copies them with the rest of the
style data; `ElementStyles::custom_named` looks one up by name.

Settings shows a **Custom styles** collapsing section below the built-in
sections, inside its own small scroll region so the Add button stays visible.
Each row has an editable name, a Remove button and the same compact type and
paragraph controls as the built-ins. "Add custom style" creates "New style",
suffixing a number if that name already exists (or collides with a built-in).
Rows edit an owned clone and write back after the draw pass; add and remove are
applied after the list has finished drawing. Applying a custom style to a
particular manuscript paragraph is deliberately out of scope for this round: it
needs per-paragraph prose structure rather than the current per-document text.

## Round 16 — the corkboard becomes an editing surface

Cards are no longer read-only thumbnails. Each one is a real `Frame` with a
single-line title field (serif) and a multi-line synopsis field (sans), plus the
same word count, status dot and label accent as before. Edits are made on the
owned card copies the view already collects, then applied by id with
`Project::document_mut` after the draw pass, so the project is never mutably
borrowed while a card is painted. Each applied change touches the document and
marks the workspace dirty.

A single click now selects the card (and clicking into either text field selects
it too). A double-click opens it in the Write editor, as does the small "Write"
button on every card, which keeps the old click-to-write behaviour discoverable.
Changing selection does not switch views.

Cards are drag sources and drop targets using egui 0.31's payload API:
`Response::dnd_set_drag_payload` on the card, `Response::dnd_hover_payload` for
the hover highlight, and `Response::dnd_release_payload` for the drop. The card's
click/drag interaction is registered before its text fields, so the fields keep
their own clicks and drag-selection; dragging from the card's padding or footer
still starts the card drag. Dropping card A onto card B calls the new
`Project::move_after(A, B)`: A adopts B's parent, is removed from its old
sibling list and is inserted directly after B, with the destination siblings
renumbered 0, 1, 2… The move refuses self-drops, missing ids and moving a folder
inside its own subtree. This gives both within-part reordering and cross-part
reparenting without a separate gesture.

"+ New card" now creates the chapter (or scene) and stays on the corkboard. The
new card is selected, and a small piece of egui temporary memory asks the next
frame to put keyboard focus in its title field so the writer can name it at
once.

The empty-synopsis placeholder is presentation only (TextEdit hint text) and is
never written back, so blank synopses stay blank.

## Round 17 — Hunspell-backed spell-checking

Detection now comes from the bundled Hunspell en_US dictionary
(`assets/dict/en_US.aff` and `assets/dict/en_US.dic`) through `zspell` 0.5, a
pure-Rust Hunspell implementation. `SpellChecker::new` takes the `.aff` and
`.dic` contents plus the old `assets/words.txt` list; the dictionary is built
once at start-up in `src/spellcheck.rs`. Because `zspell` applies the affix
rules, real inflections are accepted (`running`, `bananas`, `cat's`) and
plausible non-words are still flagged (`runnning`, `bananaz`).

`misspellings` uses `Dictionary::check_indices`, so `zspell`'s Unicode word
splitter decides token boundaries. Contractions are left alone and hyphenated
compounds are split into parts that the dictionary can verify, which removes a
class of false positives the old list-based checker had. Unique words are still
reported once, in first-seen order.

Suggestions deliberately stay on the old Levenshtein code over `words.txt`:
`zspell`'s suggestion API is behind its unstable-suggestions feature, and the
existing suggester already matches the editor's three-suggestion strip. The
toolbar, replacement and Settings switch are unchanged.

Limits: building the dictionary adds a short fixed cost to start-up, and
suggestions can still differ from Hunspell's own ordering. Proper nouns and
invented fiction names still show as misspellings, as before; a personal
dictionary remains future work.

### Round 19 — Removed Develop, Command desk leaves the rail

The **Develop** workspace was removed, together with the idea cards and the
three-act beat sheet and their backing data (`Project.ideas`, `Project.beats`,
`IdeaCard`, `Beat`). Old project files that still contain `ideas` or `beats`
keys open fine because serde ignores unknown fields; saving drops them. The
`idea.add` / `idea.update` / `idea.delete` and `beat.update` commands, the
`add_idea` MCP tool and the Develop rail icon are gone too. The Binder's
"Story development" collection entry went with them.

The **Command desk** is no longer in the left navigation rail or `View::all()`.
It stays a real workspace and command surface, but is now opened from the View
menu ("Command desk") or with `PORTMANTEAU_VIEW=agent` (also `command desk`).
The Agent icon and dispatch remain in place.

### Round 20 — Script editing ergonomics

The screenplay surface now has three editing aids that stay local to the
focused element and never change the stored project until the draw pass ends.

- **Ctrl/Cmd+1…8** sets the focused element to the matching entry in
  `ElementKind::all(medium)`. The digit key is consumed before the text widget
  sees it, so no number is typed. Palette buttons show the same shortcut in
  their hover text (e.g. "Character · Ctrl+3").
- **Character autocomplete** appears under a focused Character element. It lists
  matching names from the database's Character records, filtered
  case-insensitively by the element text, plus a "New character…" entry. The
  name list is cloned before the document is borrowed. Choosing a name writes it
  into the block; the new-character entry opens a small Name/Role window, and
  creating adds the record and fills the block with the name.
- **Next speaker** is a faint `↺ NAME` hint at the right edge of an empty
  Character element. It comes from the two most recent distinct Character names
  before the cursor, so a MARA / BOY back-and-forth suggests whichever of the
  pair did not speak last. Clicking it fills the block.

Tab/Shift-Tab cycling, Enter for the next element, Backspace on an empty
element and normal arrow-key caret movement are unchanged. All project
mutations are collected as actions and applied after the `&mut doc` scope, the
same pattern the palette, Enter and Backspace already use.

### Round 21 — Corkboard zoom, grab handle and clearer drops

The corkboard header now has a small zoom control between the card count and
"+ New card": `-`, a percentage readout and `+`. The value lives on
`PortmanteauApp` as `corkboard_zoom` (default 1.0, clamped to 0.6–1.6) and
scales the target card width from a 230pt base. Column count is derived from
that width, so zooming out fits more cards per row and zooming in fits fewer;
the card height scales mildly with the same value (clamped 180–250pt) so the
title, synopsis and footer stay visible at both ends. The control only changes
view state, not the project, so it is not saved.

Every card now paints a small three-line grab handle at its top-left, before
the kind label. It is painted rather than drawn as a `≡` character so the
bundle's fonts cannot turn it into a box, and its hover hint is "Drag to
reorder". The whole card remains the drag source; the handle is purely an
affordance.

Drag feedback is stronger and easier to read. A target card keeps a thicker
3pt accent outline and gains a vertical accent insertion bar inside its right
edge — `move_after` always inserts after the target, so the right edge is the
only possible landing side. The card that started the drag fades to 40% while
the payload is live, using `egui::DragAndDrop::payload` so the source stays
dimmed even when the pointer is over a different card. Inline title/synopsis
editing, double-click and the "Write" button are unchanged.

### Round 22 — Editor zoom and distraction-free writing

The writing surface has its own zoom, separate from the corkboard's card zoom.
`PortmanteauApp::editor_zoom` defaults to 1.0 and is clamped to 0.7–1.6; the
second row of the editor toolbar holds a compact `−` / percentage / `+` group
with "Zoom out" and "Zoom in" hints. Prose multiplies `editor_font_size` by the
zoom (and the empty-page hint follows it); screenplay elements multiply their
per-element type size by the same value, and the scene-number gutter text
scales mildly. Column widths and indents are fractions of the content width
already, so they stay proportional — at 160% the text wraps more but the page
frame does not move. Zoom changes view state only and is not saved.

Distraction-free writing is a second, independent switch:
`PortmanteauApp::distraction_free` (default false). While it is on, `update`
draws only the editor's `CentralPanel` — no top bar, rail, binder, inspector,
status bar or toasts. The editor toolbar stays, so the writer can leave without
the keyboard; **F11** toggles the mode (it used to toggle focus mode) and
**Escape** leaves it. Entering also turns on `focus_mode`, which gives the
editor its wider 860pt page and 64pt side margins; leaving does not turn focus
mode off, so the two settings stay independent. The existing "Focus" toolbar
button and the View menu still toggle focus mode on their own.

### Round 24 — Characters become a story database

The Characters workspace is now **Database**. `Project.characters: Vec<Character>` became
`Project.items: Vec<DatabaseItem>`; a record carries a `kind` (Character, Place, Event,
Prop, Custom), a `title`, free `notes`, `tags`, `related` ids and a `color`. The four
seeded characters moved across with their role, description, want, need, flaw and arc
folded into labelled note sections. The command surface replaced `character.add` /
`character.update` with `item.add` / `item.update`; `stats` now reports `items` plus
per-kind counts, and the MCP tool is `add_item`.

The screen keeps the list/detail shape: records are grouped by kind on the left, each row
showing its title and colour dot, and the right pane edits kind, title, colour, tags,
notes and related links. A related item is a clickable chip that selects it, and the
"Link an item…" dropdown adds one. Character records still show computed manuscript
appearances by matching the title against every document's `body_text()`.

Old project files with a `characters` array load (serde ignores the unknown field) but
their records are not migrated; the new `items` field defaults to empty. The script
`ElementKind::Character` and its editor autocomplete are unchanged in meaning — the
autocomplete now reads Character records from the database and uses their titles.

### Round 25 — Research attachments and pasted HTML

Research notes can now hold files beside their text. `ResearchItem` gained
`attachments: Vec<String>` and `html: String`, both `#[serde(default)]` so older
project manifests still load. Only basenames are stored in `project.json`; the
bytes live in the project folder at `assets/research/<item-id>/<basename>`.
`save_folder` keeps its atomic temp-directory swap, so it now copies the
existing `assets/` tree into the new package before the rename — without that
step the swap would have deleted every attachment on save. `load_folder` does
not read `assets/`; the view reads a file only when it draws the row.

The Research screen has an Attachments block under the note body. Image
attachments (`.png`, `.jpg`, `.jpeg`, `.gif`, `.webp`) preview inline from the
project bytes; audio, video, PDF and document attachments show their basename
and kind as local references (there is no in-app playback). The typed "Attach
file" path copies the chosen file into `assets/research/<item-id>/` and appends
its basename once; `×` removes the row and its copied file. An unsaved project
shows "Save the project to attach files" and refuses to attach, because there
is no folder to own the bytes.

"Paste HTML" reads clipboard text with `arboard`, stores it verbatim in
`item.html` and previews the raw source in a wrapped mono snippet. Any
`data:image/...;base64,...` URLs in that HTML are decoded with a small built-in
base64 decoder (no new dependency), written as `pasted-N.<ext>`, and appended
to the attachment list. "Paste image" asks `arboard` for an OS clipboard image
and writes it as RGBA `pasted-image-N.png`. Both clipboard buttons use
`arboard`, which already arrived through `egui-winit`; the Linux build works and
the image path is best-effort (a headless machine simply reports "No image on
clipboard"). Inline previews use `egui_extras::install_image_loaders` with the
`image` crate's png/jpeg/gif/webp decoders enabled.

Known limits: "Save As" to a different folder does not yet carry the old
`assets/` tree with it, and pasted HTML is shown as source rather than rendered
as a web page. Audio and video are references only by design.

Front and back matter are now driven by the binder, not by fixed titles. Every
`DocKind::FrontMatter` document in the Front Matter folder appears in the
compile output before the manuscript, and every `DocKind::BackMatter` document
in the Back Matter folder appears after it, each controlled by its own
`include_in_export` flag. The Compile screen lists those documents instead of
the old Copyright / Dedication / Author's note / Acknowledgements / About the
author checkboxes. The generated title page is still separate and controlled by
`include_title_page`.

This removes five obsolete `ExportSettings` booleans: `include_copyright`,
`include_dedication`, `include_preface`, `include_acknowledgements` and
`include_author_bio`. Old project manifests that contain them still load because
serde ignores unknown fields. The demonstration project no longer ships a
"Title Page" front-matter document; the generated title page covers that.

### Round 26b — Compile and Display merge

The separate Settings workspace is gone. Compile is now one screen with a
vertical tab rail: **PDF, EPUB, DOCX, FDX, Fountain, HTML, Markdown, RTF, TXT,
Bundle**, a spacer, then **Display**. The separate Settings view and its rail
icon were removed; `PORTMANTEAU_VIEW=settings` no longer selects a view. The
selected tab is view state (`PortmanteauApp::compile_tab`, default
`Format(Pdf)`), not part of the project.

Each output tab keeps the output path, compile action, last-export result,
per-format element styles and the "what will be compiled" list. Type-specific
parameters only show where they matter: paper for PDF/DOCX/RTF, cover image for
EPUB/HTML, and page numbers/running headers for PDF; font, size and leading
appear everywhere. Front and back matter document lists stay in two columns;
title-page and contents toggles are hidden for plain-text targets where they have
no effect.

The Display tab holds the editor measurements (`AppSettings.display`: prose and
script size/leading), the spell-check switch, the global element-style editor,
custom styles, the live preview picker, and Save defaults / Reset defaults /
Apply to current project. The prose editor uses `display.prose_size` and
`display.prose_leading` (multiplied by the existing zoom); the script editor uses
`display.script_size`. Custom styles now edit the model that is persisted:
the Display tab writes to `app.settings.styles.custom` before "Save defaults",
and each output tab writes to that format's `settings.styles.custom`, which is
stored through `Project::set_settings` and saved with the project.

The old saved-export-shortcut model was removed from the project (`Project` no
longer carries that list); old projects still load because serde ignores the
unknown key.

### Round 26c — Live compile preview

The paging estimator that powered the editor's read-only **Paged** view was
extracted from `src/ui/editor.rs` into a new shared module, `src/ui/page.rs`
(`PageLine`, `PagePlan`, `prose_plan`, `script_plan`, `page_frame`,
`paged_view` and the wrapping helpers). The editor keeps its Paged mode and
behaviour; it now imports the same code instead of owning it.

`page::manuscript_page_plan` pages the whole compiled manuscript: the generated
title page (title, subtitle and "by <author>" centered using the title-page
element styles), front matter, the draft (prose and script sections in binder
order), then back matter. Each section starts on its own page, matching the
export engine's per-section page breaks. `PageLine` gained a `center` flag so
the title page can be set centered.

The Compile output tabs now show a **Live preview** panel directly below the
compile action. It renders the manuscript pages side by side in a horizontal
scroller, with the usual paper frame and page-number footer, rebuilt every frame
from the selected format's draft settings. Changing paper, element styles or
margins updates it immediately. The caption is deliberate: this is an
approximation driven by the real compile settings, not the export engine's
output (wrapping uses a character-width estimate and the screen scale is about
1 mm → 3 points). The Display tab does not show it.

### Round 27a — Compile three-column layout and page navigation

The Compile screen's output tabs now use three columns inside the content frame.
The far-left rail keeps the output-format buttons (and Display). The middle
column (~400 pt wide, scrolling) holds the layout parameters: output path and
action, per-format element styles, page and type settings, the reset-to-base
row, the front/back matter lists and the "What will be compiled" order. The
right column (remaining width, scrolling) is the live preview. The Display tab
keeps its old single-column layout for now.

The preview is now a **single page**, not a sideways filmstrip. It has `‹ Prev`
/ `Page N of M` / `Next ›` controls, disabled at the ends, and a **Section**
picker that lists the title page, front matter, draft sections and back matter,
and jumps to the first page of the chosen section. `PortmanteauApp::preview_page`
is view state (0-based, default 0): it resets to the first page when an output
tab button is clicked and is clamped to the page count each frame, so narrowing
the paper or toggling the title page cannot leave it out of range.

`page.rs` gained `PreviewSection { label, page_count }` and
`ManuscriptPreview { plans, sections }`, produced by
`manuscript_preview(project, settings)`. The section labels are the document
titles, with "Title page" for the generated page and "Manuscript" for the
empty-project placeholder. `ManuscriptPreview::section_start` /
`section_starts` give cumulative page offsets. `manuscript_page_plan` was
folded into `manuscript_preview`; its one caller in `compile.rs` was updated.

### Round 27b — Settings returns; Compile loses the Display tab

Display settings moved back out of Compile into a dedicated **Settings**
workspace, pinned to the foot of the rail just above the avatar (a gear icon).
Settings is a tabbed screen: **Preferences** (spell-checking, with a muted
"more coming soon" note for future options) and **Display** (the old Compile
Display tab: live element proof, editor type sizes, default element styles and
custom styles, Save/Apply/Reset actions). The default tab is Preferences.

The Display tab also gained the manuscript preview near its top. The
single-page preview panel — `‹ Prev` / `Page N of M` / `Next ›`, section
picker, paper frame — is now a shared helper
`ui::views::manuscript_preview_navigator(project, settings, page, ui)` with
`section_for_page` alongside it. Compile's right column and Settings → Display
both call it; they keep independent page cursors (`app.preview_page` and
`app.settings_preview_page`), so turning pages in one does not move the other.
Settings feeds it `project.settings_for(ExportKind::Pdf)` as the representative
page.

Compile now has only the output-format tabs; `CompileTab::Display` was removed
and the screen is a straight three-column format view. The mobile/memory cost is
nil: the paging estimate is recomputed per frame exactly as before.

### Round 28a — Compile page fixes

The live preview in `ui::page` now honours the full element style, not just
size and leading. `PageLine` gained `font`, `align`, `first_line_indent`,
`right_indent` and `after`; `page_frame` picks the bundled serif/sans/mono
family with `theme::family_for_font` (falling back to the old `mono` flag when a
style has no family), aligns left/centre/right (Justify is drawn as left),
applies the first-line indent only to the opening wrapped line of a paragraph,
shrinks the text column by the right indent, and adds the style's `after` space
below the last line of a paragraph or script block. `prose_plan`,
`script_plan` and `title_page_plan` pass the matching style fields through, so
editing one element's font, alignment, indents or before/after spacing changes
that element in the preview only. Script transitions stay right-aligned; the
title page stays centred.

The element-style rows are now a four-column `egui::Grid` (label + control
pairs) inside each card, with the element name above it. Nothing wraps
mid-row at the ~400 pt middle column. The Prose and Script sections can be
greyed out: `element_styles_editor` takes `grey_prose` / `grey_script`, Compile
disables the group that cannot apply to the project medium (Novel → script
greyed; Film/Television/Theatre → prose greyed; Mixed → neither), and Settings
passes `false, false` because its defaults apply to every project.

"Where it goes" now has separate **Folder** and **Filename** fields. The
filename defaults (as a hint) to the export engine's `<slug>.<ext>` and is
stored per format in the new `ExportSettings::output_filename`. Compile passes
the joined folder + filename as the `export.run` path; a blank filename keeps
the old folder-only behaviour (and a blank folder still means `exports/`).

## Round 28b — header & footer controls

The Compile "Page & type" panel no longer carries global type-size and leading
DragValues; element styles own those, and paper size remains for print formats.
A new "Headers & footers" panel (PDF) edits the local `HeaderFooter` clone and
commits it after the draw pass. Page numbers gain format (Arabic/lower Roman/
upper Roman), location, alignment, edge spacing, first-page visibility and a
start number. The running header can use custom text or fall back to the book
title, with its own alignment and top spacing. `export.run` and
`export.settings.update` accept the same values as a nested `header_footer`
object and merge only the supplied fields.

## Round 29 — Settings mirrors Compile; editors use the default styles

The Settings → Display tab is now a two-column layout like Compile. The left
column is a single **Display and default styles** card: the built-in and custom
element-style editors, the Save defaults / Apply to current project / Reset
defaults buttons, and the config-file path. The right column is the shared
`manuscript_preview_navigator`, previewing the whole manuscript with the global
default styles rather than the current project's per-format settings. The old
"Editor display" size/leading grid, the small per-element live preview card and
the standalone Editing card are gone; the manuscript preview is the only
preview and the spell-checking switch lives on Preferences.

The Writing surface now draws from the same default element styles. Prose takes
its font from `styles.body.font`, its size from `styles.body.size` and its line
spacing from `styles.body.leading`. Screenplay elements look up the matching
`styles.<element>` through `page::script_element_style`, so font, size and
indent match the paged preview; the editor zoom still multiplies the size.
Paragraph alignment, first-line indent and right indent cannot be represented
inside a single continuous `TextEdit`, so those remain preview/Compile-only.

`DisplaySettings` and `AppSettings::display` were removed. Older config files
still load: serde ignores the now-unknown `display` object, and the editor
falls back to the built-in element styles.

## Round 30 — Tab owns the screenplay block; the character popup survives focus loss

Two keyboard/pointer fixes on the script editor.

**Tab and Shift+Tab change the element type only.** `script_page` already
consumed Tab and set `cycle_at`, but egui's focus navigation ran first: it reads
the focused widget's `EventFilter` at the start of each pass, and `TextEdit`
installs `tab: false` while it draws. So after each block is added,
`ui.memory_mut(|m| m.set_focus_lock_filter(block_id, EventFilter { tab: true,
horizontal_arrows: true, vertical_arrows: true, escape: false }))` is called
*after* `ui.add(edit)`; the filter is stored for the next pass, where Tab and
the arrow keys would otherwise move focus between widgets or blocks. Tab still
cycles the element kind once, the caret stays in the block, and `escape: false`
leaves Escape free to drop focus as before.

**The character autocomplete is no longer tied to text-field focus.** It used
to render only while the Character block had focus, so moving the pointer to a
name unfocused the field and unmounted the popup before the click landed. The
open popup is now view state: `PortmanteauApp::character_menu:
Option<(String, usize)>` holds the document id and block index. It is set when
a Character block is clicked or its text changes, drawn whenever it matches the
current block, and cleared when a name or "+ New character…" is chosen, on
Escape, and when a non-Character block is clicked. The "↺ next speaker" hint
lives in the same popup function, so it gains the same persistent behaviour.
Runtime click-testing still needs a real window; `--screenshot` only proves the
screen draws.

## Round 31 — All-caps becomes a style option; Shift+Tab cycles backward

**Casing moved from element kind to element style.** `ElementStyle` gained a
`uppercase` flag (`#[serde(default)]`, so older project files still load). The
built-in defaults turn it on for Character, Scene heading, Transition and Act,
and leave Action, Dialogue, Parenthetical, the title-page styles, prose and
General mixed-case. `ElementStyles::style_for_kind` now owns the element-kind
mapping that used to live in `page::script_element_style`; the page module keeps
a thin wrapper so the editor and preview share one table. Every element-style
row in Compile, Settings and the per-format editors has an "All caps"
checkbox, and `style.update` / `export.settings.update` accept
`{"character":{"uppercase":true}}` through the same merge helper as the numeric
fields.

The option is authoritative in all three places the script appears. The editor
uppercases a block's stored text when its style says so and the text changes
(ASCII names keep their length, so the caret stays put; combining characters or
Unicode case pairs could move it). The paged preview uppercases `PageLine.text`.
The PDF, EPUB, DOCX, FDX, HTML, Markdown and RTF writers branch on
`settings.styles.style_for_kind(block.kind).uppercase` instead of the old
`ElementKind::is_uppercase`; the EPUB and HTML stylesheets also make their
`text-transform` conditional so switching the option off really produces mixed
case. `portmanteau-core::script` keeps its kind-based helper because Fountain
and plain text are interchange formats, not the writer's house style.

**Shift+Tab now walks backward.** `script_page` used to collapse Tab and
Shift+Tab into the same `cycle_at: Option<usize>` and always call
`ElementKind::next`. It now carries `Option<(usize, bool)>`; plain Tab records
`true` and calls `next`, Shift+Tab records `false` and calls `prev`. The block
stays selected and focused as before.

## Round 32 — Headless UI tests for the script editor

The script-editor interactions that caused the recent bugs now have
deterministic tests that run under `cargo test` with no window, display or GPU.
`src/ui/editor.rs` has a `#[cfg(test)] mod ui_tests` that drives the real
`show()` through `egui::Context::run` with hand-built `RawInput` and `Event`s —
egui's own harness, so no new dependency. Four tests cover Tab / Shift+Tab
cycling, all-caps storage on a character cue, the character menu opening while
typing, and the pure `next_speaker` seesaw.

Two limits are deliberate. First, the tests assert on project/view state and on
which widget holds focus, not on pixels or accessibility labels: finding a
widget by its visible text would need accesskit (e.g. `egui_kittest`), which is
not a dependency, so the character menu is tested as state rather than by
clicking a name. Second, each test installs the bundled fonts and builds the
demo project; that keeps the suite independent of the writer's saved settings
but costs roughly half a second for all four tests.

The Tab test also pins down a real bug in the old code. `consume_key` ignores
extra Shift/Alt modifiers, so the plain-Tab check swallowed Shift+Tab and sent
both forwards; Shift+Tab now has to be matched first. Removing the
`set_focus_lock_filter` call makes the same test fail, because egui then moves
focus to the next widget instead of leaving Tab with the block.

## Round 33 — Mouse-click tests with egui_kittest

`egui_kittest` 0.31 is now a dev-dependency. Three click tests in
`src/ui/editor.rs` use AccessKit labels instead of pixel coordinates: clicking
a suggested character name fills the Character cue and closes the autocomplete;
clicking `+ New character…` opens the new-character modal; and clicking the
`Dialogue` palette button retypes the selected block. The app sits in an
`Rc<RefCell<_>>` because `Harness` owns the drawing closure across frames. One
quirk: `Context::set_fonts` applies at the next pass, so the harness closure
installs the bundled font families and skips drawing on its first frame.


## Round 34 — egui 0.37 migration

The desktop shell and tests moved from egui/eframe 0.31.1 to 0.37.0. This was a
dependency upgrade only: no screen, feature or visual token changed. The
mechanical API updates were:

- `eframe::App::update(ctx, frame)` is now `App::ui(ui, frame)`. The root `Ui`
  is handed to the app, and `egui::Panel::{top, bottom, left, right}` replaces
  `TopBottomPanel` / `SidePanel`; panels now show into a `Ui`, not a `Context`.
  `exact_width` / `exact_height` became `exact_size`.
- `TextEdit::frame(bool)` takes a `Frame`; `frame(false)` is now
  `frame(Frame::NONE)`. The custom prose layouter now receives a
  `&dyn TextBuffer` rather than `&str`, and font layout uses `fonts_mut`.
- Menus close with `ui.close()` instead of `ui.close_menu()`;
  `Response::horizontal_align` became `align(Align2)`.
- `Context::style` / `set_style` became the theme-aware
  `style_of` / `set_style_of`. The app pins `Theme::Dark` so the ink-and-paper
  palette is independent of the host OS theme.
- Screenshots are delivered by callback (`Context::request_screenshot`) rather
  than an `Event::Screenshot`; `--screenshot` still draws 120 frames, saves the
  PNG and closes the window.
- Headless tests call `Context::run_ui` (the `run` helper was removed) and
  explicitly clear the unapplied texture deltas. `egui_kittest`'s harness now
  builds a `Ui` closure (`build_ui`) and enables an accessibility check by
  default; the click tests opt out because the editor's medium `ComboBox` has no
  accessible name, exactly as it had none in 0.31.
- `Id::new` is deprecated for `Id::unique`, and the glow backend is an explicit
  eframe feature in 0.37 so `--screenshot` keeps using the same renderer.

`Cargo.lock` carries eframe, egui, egui_extras and egui_kittest 0.37.0, with no
0.31 copies left. Build, 93 tests, all seven workspace screenshots and the CLI
stats/PDF export were re-run after the upgrade.

## Round 35 — egui `CompletionPopup` replaces the custom character menu

The screenplay character autocomplete is now `egui::CompletionPopup` (0.37) over
the cue's `TextEdit`, instead of the painted `egui::Area` of buttons driven by
`PortmanteauApp::character_menu`. That view-state field is gone. The popup lives
with the text widget's id `script_block/<doc>/<index>` and gets:

- `word_boundary(|c| c == '\n')`: a cue is one line, so the whole line filters
  the list. Matching is a case-insensitive `contains` over the project's
  `ItemKind::Character` titles.
- an empty cue in a back-and-forth offers `↺ <next speaker>` as its only name
  suggestion (the pure `next_speaker` helper is unchanged);
- a final `+ New character…` row whose `insert` is the sentinel
  `"\u{1}new-character"`. Accepting it makes the editor restore the cue text
  captured before `.show(..)` and open the existing new-character modal, so the
  sentinel never reaches the document.

The popup keeps focus in the `TextEdit`, consumes only unmodified
Up/Down/Enter/Escape, and therefore leaves Shift+Arrow (selection) and
Ctrl+Arrow (word jumps) to the widget. Enter accepts; Tab still cycles the
element type because the editor consumes it before the TextEdit. The editor
reads Enter after the popup for a Character cue: if the popup did not consume
it, Enter still starts the next element as before. Escape closes the popup and
leaves the text untouched.

Tests now drive the popup through AccessKit: Up+Enter inserts the second
suggestion, Escape removes the suggestion buttons without changing the text,
Enter accepts a filtered single name, the next-speaker row fills an empty cue,
and script/prose tests pin Shift+Arrow selection, Ctrl+Arrow whole-word moves
and plain-arrow caret movement without focus or `selected_block` changes. The
prose body gained a stable `prose_body/<doc>` id so those tests can read its
`TextEditState`.

## Script formats (screenplay, TV, stage)

- The continuous script view is a true US Letter sheet (1.5" left, 1" right margin, 12 pt Courier, 6 lines/inch). Each paragraph wraps in its own column (left/right indent, hanging wraps, space before/after, alignment): `script_flow_galley` in `src/ui/editor.rs` lays paragraphs out separately and stacks their rows into one galley, so a single TextEdit still owns the caret.
- Three independent script stylesheets: `film-screenplay`, `tv-script` (one-hour drama: film layout plus centred ACT headings) and `stage-play` (Samuel French: centred cues, full-width dialogue, italic stage directions indented 1.5"). A document uses the sheet for its medium. Older projects and configs gain the missing sheets on load (`ensure_style_sheets`).
- The shared element styles (Settings → Display → "Film screenplay") only mirror prose and film. TV and stage are edited under "Writing behavior · per-format styles", each with a "Reset to industry standard" button.
- `ElementStyle.italic` is new. Not yet honoured by the Paged view or the PDF/DOCX/FDX writers; that belongs to the compiler work.
- Page margins are per stylesheet (`StyleSheet.margins`; film/TV 1.5" left and 1" elsewhere, stage 1" all round) and editable under each sheet in Settings. The editor honours them; the Paged view and the compilers still assume 1.5"/1" and need to read the sheet's margins.
- The format switch lives only in the inspector's Document panel; the editor toolbar dropdown is gone.
- Known gaps: act-per-page breaks and bold/underline are not modelled.

## Compile selection (commit A of the compile plan)

- A compile is one kind of manuscript: prose, film screenplay, TV script or stage play (`CompileType` in `crates/portmanteau-core/src/compile.rs`). `Project::compile_plan` picks the included documents and lists every skipped one with a reason ("Different format: stage play", "Excluded from compile", "In the Research folder"). `compile_plan_for` also accepts the binder selection, which automatic mode uses to choose the type.
- Scope is the whole draft or one binder item and its descendants (`CompileScope`). Front and back matter, contents and chapter numbering apply to prose only; script compiles get a script title page.
- "Write each script as its own file" groups included scripts by top-level folder (episodes) and writes one file per group; `ExportInfo.files` lists them.
- The Compile screen has Manuscript and Scope selectors, shows only the panels that apply, and lists skipped documents. The Paged view and the compile preview page through the same plan, so they no longer show other formats.
- Commands: `export.preview` and `export.run` accept `compile_type` (`auto`, `prose`, `screenplay`, `tv`, `stage`), `scope` (`draft` or a document id) and `each_separately`. `export.preview` returns `included` and `skipped` with reasons.

## PDF on krilla (commit B of the compile plan)

The hand-written PDF writer is gone. `crates/portmanteau-export/src/pdf.rs` now
does layout, and `krilla` (with `skrifa` for metrics) draws the finished pages.
Layout and drawing are separate: `pdf_layout` returns positioned pages and is
the single source of truth for pagination, so the Compile screen's page estimate
is the count the writer will actually produce. The estimate is cached by project
word count and settings so the panel does not re-measure a novel every frame.
The page image beside it is still a rough visual approximation, labelled as such.

- Fonts are bundled: Liberation Serif, Sans and Mono in regular, bold and
  italic; DejaVu Sans covers characters the chosen face lacks. Every face is
  embedded and subsetted. The output is PDF 1.7 with document metadata.
- Script pages come from the document's own stylesheet (`project.style_sheet_for`),
  including its margins, element indents, alignment and italic. Film, TV and
  stage therefore print differently from one settings sheet, and `FADE IN:` is
  flush left while other transitions stay right-aligned — only when they are
  real blocks in the document.
- Script page size follows the Paper setting (US Letter by default); the same
  setting now writes `<w:pgSz>` in DOCX and `\paperw`/`\paperh` in RTF. Script
  page numbers are top right as `1.`, `2.`, with none on the title page; the
  first page of script is page 1.
- Prose keeps the book layout: title page, contents with real page numbers
  (honouring the start number and numbering style), front/back matter, running
  headers, footers and synopsis/notes options.
- The compiler adds no content: no `FADE IN:`, `CUT TO:`, `THE END` or blank
  separators. What the writer typed is what the page shows.
- The Compile button now reports exactly where the file went. The "Writes …"
  line shows the resolved absolute path (`~` for the home folder) and the
  success toast names the file; previously it showed a relative `exports/…`
  path, so a compile that worked could look like nothing happened. A UI test
  clicks the real "Compile PDF" button in the Compile view and checks the file
  on disk and the toast. The top-bar "Compile ▸" button only opens the Compile
  screen; its tooltip now says so.
- `cargo test -p portmanteau-export` checks real files with `pdfinfo` (page size,
  page count), `pdffonts` (embedded and subsetted) and `pdftotext` (text
  round-trip, en dash, page-number position, no invented transition), skipping
  those checks when the poppler tools are absent. DOCX and RTF page sizes are
  covered for all four papers.

## Script page geometry on smaller paper (follow-up)

The first real TV export looked wrong on the demonstration project's A5 paper:
margins and type were proportionally huge, parentheticals printed one character
per line and dialogue broke every word or two. The film/TV sheet is designed for
US Letter (12 pt Courier, 1.5" left and 1" elsewhere, cue at 3.7", dialogue
2.5"–6"), and those absolute point sizes were being applied unchanged inside a
5.8" page.

The whole script sheet now scales with the paper. The scale is the chosen page
width over 612 pt: margins, element sizes, leading, spacing and indents all
multiply by it, so a smaller page is the editor's Letter sheet reduced. On
Letter the scale is 1 and nothing moves. On A5 the sheet is 68.5%: type is
8.2 pt, margins are 1.03"/0.68", and action/dialogue still hold the same words
per line as the editor. Parentheticals no longer collapse. Stage layout scales
the same way. The Compile preview uses the same scale, so its paper and type
match the file rather than showing 12 pt inside a Letter frame. A trailing space
that overflowed the column no longer pushes the last word to the next line,
which is why the A5 action lines now break exactly where the editor's do. Tests
check the exact Letter geometry (cue at 266.4 pt, dialogue at 180 pt), that A5
dialogue starts at the scaled 1.5"+1" position with scaled 8.2 pt type and the
same words per line, and that the preview carries the same scale.

The compile toast now carries the written file as a link. Its full path is
shown (home folder abbreviated to `~`); clicking it opens the file, or its
folder if the file has since moved. A shell-level test renders the toast and
finds the link by role, and the compile-button test checks the path handed to
the toast is the file actually written.

The script title page also wraps against the real text width and scales its
type with the sheet, so a long title cannot run past the right margin on a
narrow page.

## US Letter by default

Every new export format now starts on US Letter, and the demonstration project
was changed from A5 to US Letter too. Portmanteau is used on a North American
desk, and A5 made the first compiled pages smaller than the Letter sheet in the
editor. A4, A5 and trade paperback remain available per format in Page & type,
and a project's saved paper choice is still honoured. The narrower-paper tests
stay because they check how a script behaves when the writer deliberately picks
A5, not what the default is.

## Plan: releases, updates and a web build (2026-11-22)

Planning only, no code. After an interview the owner chose: notify about
updates first and install them from inside the app later; check automatically
once a day (switchable) plus Help › Check for Updates…; plain archives per
platform like easyCue3; and a full web version with projects in browser storage
and `.zip` in/out. The phases, rule changes (a network exception for the update
check, "native plus web") and risks are in `docs/release-and-updates-plan.md`.

## Releases, update notice and welcome project (2026-11-22, phases 0-2)

Built from `docs/release-and-updates-plan.md`: one workspace version; app icon
and Windows resources; Help menu (About, Check for Updates…, releases link);
`ci.yml` (build and test on three systems, plus a Linux screenshot check) and
`release.yml` (tag-triggered archives with checksums); `portmanteau-update`
crate and the top-bar update icon, panel, daily check and Settings switch;
`portmanteau-cli check-updates`; the welcome project and startup fallback.
The workflows are unproven until the first push. See `docs/releasing.md`.

## Web groundwork, zip projects and doc trim (2026-11-22)

Storage split into pure `package_files` / `project_from_files`; project zip
(`archive.rs`, `project.pack`, `project.open_zip`, File menu); libraries verified
for `wasm32-unknown-unknown` and a CI job added; README rewritten around the
goal and current status with credits (icon: Streamline Freehand, CC BY 4.0);
old plans removed (`docs/compile-and-pdf-plan.md`, `.team/`) and the roadmap cut
to open work. Details: `docs/release-and-updates-plan.md`, progress log.

## 2026-11-22 — spell-check on one standard stack

Replaced `zspell` plus the unlicensed `assets/words.txt` suggestion list and
home-made Levenshtein code with `spellbook` (MPL-2.0, the Hunspell-compatible
engine behind Helix), which checks and suggests from the same bundled
LibreOffice Hunspell dictionaries (en_US from SCOWL, en_GB LGPL). Licence
notices now ship in `assets/dict/README_en_*.txt`; `THIRD_PARTY.md` updated.

## 2026-11-22 — app shell runs in the browser (W4)

`scripts/build-web.sh` → `../webroot`; test with `python3 -m http.server` and
`chromium --headless=new --use-angle=swiftshader --enable-unsafe-swiftshader
--virtual-time-budget=40000 --screenshot=… http://127.0.0.1:PORT/`. Desktop-only
code lives behind `cfg(not(target_arch = "wasm32"))`; `src/platform.rs` and
`src/update_web.rs` are the browser stand-ins. Debug wasm is ~38 MB; use
`--release` for anything shared.


## Compile redesign build log (2026-11-23)

See the "Compile redesign" section of `docs/roadmap.md` for what is done and
what is next. Things worth knowing:

- Compile's settings column is three tabs (`CompileSection`): Contents, Layout,
  Styles. `PORTMANTEAU_COMPILE_SECTION=layout|styles` opens one for screenshots
  (use a fresh `XDG_CONFIG_HOME` to open on PDF).
- `HeaderFooter` was replaced, not extended: the old `running_header`,
  `header_text`, `number_location`, `number_align`, `number_on_first_page` and
  `HfLocation` are gone. `export.settings.update` takes the new
  `header_footer` shape (see `merge_header_footer` in the API crate).
- Page numbers count the title page (it prints none). Contents is inserted as an
  empty page first so its page numbers come from the same `page_labels` as the
  footers.
- Mirroring is a post-pass in `pdf_layout` (`mirror_pages`): the text block is
  laid out with the inside margin on the left, then left-hand pages shift by
  `right - left`. Line breaks and page counts do not change.
- Verified by looking: a mirrored 5.5 x 8.5 PDF measured with `pdftotext
  -bbox-layout` (right-hand text at 65.2 pt, left-hand at 48.2 pt), and a
  contact sheet of a templated PDF (roman front matter, body restarting at 1,
  author left / chapter right running heads, no head on chapter openers).
  Not verified in Word: the DOCX `mirrorMargins` part and RTF `\margmirror`
  are covered by string tests only.

## 2026-11-24
- Committed the Compile redesign (ead59f6).
- DOCX headers/footers: `docx_furniture_part` writes header/footer parts with
  tab-stop slots and Word fields; odd/even via `evenAndOddHeaders`, first page via
  `titlePg`. Checked with wordcraft-cli (`convert --strict`, pdftotext).
- Security review follow-ups: EPUB cover from a project file must be a relative
  path under `assets/` (no `..`, symlinks resolved, picture signature and size
  checked); `project.set_cover` copies through `checked_project_dir`
  (symlink-safe, temp-and-rename), which `checked_research_dir` now shares.
- Pictures in prose, first pass: `picture.rs` (safe loader under `assets/`,
  PNG/JPEG sizes, `picture_size_pt`, `ProseParagraph::standalone_image`);
  `PdfPageLayout.images` + `Flow::picture` + krilla `draw_image`; DOCX
  `docx_prose_or_picture` (media parts, `rIdImgN`); RTF `\\pict`; EPUB
  `PictureMode::Packaged`; HTML `PictureMode::Embedded` (base64). The project's
  folder reaches every writer and preview through `Project.asset_root`
  (set on open/save, never serialised) copied into `settings_for`. Build now
  needs krilla's `raster-images` feature (png, zune-jpeg, gif, image-webp,
  imagesize crates, downloaded at build time only). Verified: PDF, DOCX (WordCraft),
  RTF (WordCraft), EPUB (ebook-convert) and HTML (chromium) all show the picture.
- `chapters_start_right` (prose PDF): `Flow::page_break_to_right`, with `parity_shift` accounting for the contents page inserted afterwards. Picture loader hardened after review: no links anywhere under `assets/`, max 12,000 px a side / 60 MP, preview textures downscaled to 2048.
- Pictures round 2: captions print under standalone pictures in all writers (`ProseParagraph.captioned`, caption paragraph generated in `content::prose_paragraphs`; PDF reserves room so it stays with the picture). Insert image gains a size choice (`ImageInsertState.width`; default `DEFAULT_PICTURE_WIDTH` 324 pt, was 240 on the long side). Markdown/Fountain/FDX deliberately keep placeholders: a single text file has no assets folder to point at.
- Pictures round 3 (wrap/align/padding): see roadmap. PDF float = `FloatBox` on `Flow` (one at a time, per page; later lines narrower via `wrap_chars_with`, a following full-width picture starts below it). Caption of a wrapped picture is generated as a `float_caption` paragraph that PDF/web skip (they set it under the picture) and DOCX/RTF print normally. Picture edits through `document.picture` are not in the editor's text undo (use Versions).

## UI themes (branch feature/ui-themes)

- `src/theme/palette.rs`: the single list of 22 named colours (`palette!`), the four built-ins
  (Light, Dark, Colourful, Monochrome), `Theme` JSON (`name` + `colors` as `#rrggbb[aa]`; missing
  keys take Light's value; dark is derived from the window colour). Widgets read `theme::TEXT()` etc.
- `src/theme/files.rs`: themes folder (`<config>/portmanteau/themes`), load/import/save/delete.
- Settings > Appearance (`views/appearance.rs`, `appearance_preview.rs`): dropdown, Duplicate/Import/
  Export/Delete, colour editor with descriptions, live preview. Built-ins are read-only.
- Deliberately NOT themed: compile/export output, the print preview pages (`ui/preview.rs`), and the
  database item colour swatches (user-chosen data).
- Dev aids: `PORTMANTEAU_THEME=<id>` and `PORTMANTEAU_SETTINGS_TAB=2` with `--screenshot`.

## Localization (branch feature/localization)

- `src/i18n.rs`: English-text-as-key `tr()` / `trf()`; language JSON files in `<config>/portmanteau/languages`
  (same open structure as themes); built-in French at `assets/languages/fr.json`; the template
  `assets/languages/template.json` is generated by a test (see `docs/localization.md`).
- Settings > Preferences > Interface language: picker, Import…, Export template…
- Test and screenshot runs ignore the user's saved theme, language and view settings, and screenshot
  runs never write the config (`settings::set_read_only`). This fixed a bug where screenshots with
  `PORTMANTEAU_THEME` / `PORTMANTEAU_PAGED` rewrote the writer's saved preferences.
- Help > "Help and guides…" opens the GitHub wiki.

## Line breaks, paragraph style in prose, untitled documents, spelling fix (2026-11-28)

- Shift+Return types `LINE_BREAK` (U+2028, `portmanteau_core::LINE_BREAK`) into the editor text; `RichDocument::replace_range` turns it into
  `InlineContent::HardBreak` and `RichParagraph::editor_text` writes a HardBreak back as U+2028, so a break no longer looks like a
  paragraph's "\n" (before, paragraph numbers drifted after a break). Layout draws it as a newline (`visible_line_breaks`).
  `editor::shift_return_breaks_line` (called in `App::draw`) rewrites the key press for any field registered through `mark_rich`.
  FDX export now writes a break as a newline in `<Text>` (it wrote a space); FDX import reads it back. DOCX `w:br`/`w:cr`
  (not page breaks) and Fountain line runs were already read.
- The paragraph-style dropdown (`paragraph_style_dropdown`) is shown for prose too and restyles every paragraph the selection touches.
- A new chapter or scene has an empty title (`document.create` without a title also gives ""). `Document::display_title()` (English) is
  used by exports and find; the UI uses `ui::display_title` / `ui::title_hint` (translated). Exports print no heading for an untitled
  chapter and name it "Untitled chapter" in contents, EPUB menu and PDF outline.
- Bug: a spelling correction in a research note was undone by the write-back of the stale text buffer; fixed with a kittest.
- Editor headings: a style's italic was lost whenever the paragraph was laid out (the mark logic overwrote it), and Justify was
  ignored; both fixed. Bold and the ink of headings stay the editor's own (the model has neither property; every export bolds headings).

## Import styles, Writing styles, covers, Canadian English, Research paste (2026-11-28)

- **Import review**: the style dropdown of Word/FDX files gains "Create new style “X”" (token `new:<Name>`, `Target::New`). The importer leaves the placeholder style id `new:<Name>` on the paragraphs; `Workspace::create_imported_styles` (API) then adds a style of that name to the document's style sheet (copy of the sheet's default style's look, id from the name) or reuses one of that name. Default stays as before; a hint under "Paragraph styles" explains the choice.
- **Settings > Display** is one "Writing styles" section. The old "Writing behavior" sheet editor (`style_sheets_editor`) is gone: "Enter →" (next style), "Display uppercase" and, for script formats, page margins now sit under the element being edited in `style_editor` (its new `sheets` argument; Compile passes `None`). TV and stage look is still stored in their own style sheets (not the shared element styles), so for those two the editor edits the sheet style's format directly. "Reset to industry standard" is removed: "Reset defaults" does the same for every sheet (both rebuild from `ElementStyles::default()`). Lost with the section: renaming/choosing the sheet's "Default paragraph" and adding custom styles inside a sheet (the style editor's "New style" makes custom styles and syncs them by name). Inheritance is unchanged: new projects copy these sheets and `ElementStyles::update_from_sheets` mirrors them into the project's element styles, which export formats defer to until changed in Compile; `text_transform` (Display uppercase) is also read by the PDF/FDX/content writers.
- **Covers**: .png, .jpg and .jpeg already worked in the dialogs, `project.set_cover` and the EPUB/PDF/DOCX writers; now pinned by an API test. PDF covers were not added (no rasteriser among the dependencies).
- **Spelling**: `en_CA` (Hunspell, SCOWL 2020.12.07 build from the LibreOffice dictionaries, same permissive SCOWL licence as en_US; see THIRD_PARTY.md) is bundled and is the default for new installs and the English fallback. The label is "English (Canada)".
- **Research paste**: on the Research page Ctrl/Cmd+V attaches files copied in a file manager (clipboard file list, or pasted text that is absolute paths / `file://` addresses) and clipboard pictures (saved as "Pasted picture <date time>.png") to the open note via `research.attach`; the Write view still inserts pictures inline. Dropped files already attached.

## Binder drag and drop, pinned writing (2026-11-28)

- **Binder drag and drop** (`src/ui/binder.rs`): rows are drag sources and drop targets (egui `DragAndDrop`). `place_for` turns the pointer's height inside a row into `Place::{Before, After, Into}`; `drop_position` turns that into a folder and index (refusing the row itself and its own subtree) and the drop runs `document.move`. `document.move` gained `index` and `before` (with `parent`); `Project::place_document` does the reordering (the corkboard's `move_after` stays). Hovering ~0.6 s over a closed folder opens it. Tests: core/API command test, pure drop-position tests and a pointer-drag kittest (rows record their rects under `cfg(test)`). Menu Move up/down unchanged.
- **Pin writing** (`App::pin_writing`, top-bar button on every page but Write, `PORTMANTEAU_PIN=1` for screenshots): `writing_is_pinned()` then draws `editor::show` in a resizable right panel (480-980 px) beside the page. No change to the editor. It is off in Focus mode and when Research has the same document open (two editors on one text would share widget ids). Typing there counts as writing time. Not wired in the pinned mode: Ctrl+F find bar, picture paste/drop (Research page paste attaches files to its note instead), binder/inspector. Not saved between sessions.


## 2026-11-28 styles, tabs, fixed folders

- `ParagraphStyle.text_transform` and `TextTransform` are gone: `ElementStyle.uppercase` ("All caps") is the one setting. `ElementStyle` gained `bold`, `underline`, `strikethrough`; chapter heading and title page title default to bold, and no writer forces headings bold any more. PDF draws underline/strike (`Face`), DOCX/HTML write them. Super/subscript was tried and removed (owner: never a whole-paragraph style).
- Settings > Display has an "Editing" switch: new-project defaults or the open project (`display_edits_project`). Custom styles show only for the manuscript types whose sheet has them. Compile's style list adds the project's custom styles.
- The editor's chapter title is laid out in the `chapter-heading` style (`heading_title_galley`).
- Tab / Shift+Tab (`editor/tabs.rs`) in prose, research, database and synopsis/notes fields; a tab prints as an em space in PDF, `&emsp;` in HTML/Markdown, `<w:tab/>` in DOCX. Script editors keep Tab = next element type.
- Draft, Research, Front Matter, Back Matter are fixed (`Document::is_special_folder`): no rename/move/delete (API, binder). `Project::normalize_matter` sets the kind of everything inside Front/Back Matter, so compile places it at the front or back.
- Word import reads bold/italic/underline/strike from paragraph styles, character styles and document defaults, not only from the run.
- Research: Ctrl+V attaches a clipboard picture even when the clipboard also carries text.
- Custom styles in the prose sheet were never copied into the project's element styles (`update_from_sheets` skipped them), so they were missing from Settings and could not be edited or removed. Fixed; removing a custom style in Settings also removes it from the sheets (`repair_paragraph_styles` re-points paragraphs), renaming renames it there. In "This project" mode the defaults buttons are hidden.
- `Document.show_title` (default on; off for front/back matter, which turns on again if the page leaves the folder): the compile writers print no heading for a document without it (`Document::heading_title`, `section_title`). Inspector toggle "Show title in compile"; `document.update` accepts `show_title`.
- Clipboard pictures: with no text on the clipboard egui-winit sends `Event::PasteImage` and no V key, so Research and Write now watch for `PasteImage`.
- Style audit: `crates/portmanteau-export/src/style_audit.rs` sets every character/paragraph setting on every element (prose body, chapter heading, a custom style; film, TV and stage elements) and checks that PDF, HTML and DOCX show it; `the_editor_shows_every_character_setting_of_every_style` does the same for the editor layout. Fixed from it: chapter-heading All caps (HTML/DOCX), heading first-line indent and a heading smaller than the body (PDF), chapter heads keep their space above at the top of a page, PDF preview draws underline/strike. `ExportKind::applies_text_look` says which formats use the look; the others only follow All caps and Compile shows only that.
- `ExportSettings.toc_after`: the Contents follows that front-matter document (`content::toc_slot`; PDF inserts its contents page after the document's pages).
- Spelling speed: `SpellChecker` remembers each word's verdict (`verdicts`, cleared when `generation` changes) and the panel's list is cached by text hash + dictionary generation (`spelling_words`, `App.spell_list`). The panel draws only visible rows (`show_rows`), one line per word with count, Ignore and Add to dictionary; clicking a word goes to its first place (`first_instance` -> `CaretRequest`) and shows suggestions for that word only.
- Manual line breaks (Shift+Enter, `LINE_BREAK` U+2028): `script_flow_galley` overwrote every row's `ends_with_newline`, so the break was not counted and the caret and all later characters sat one place early per break. Rows that end in a line break now keep their newline flag (test `a_manual_line_break_keeps_the_caret_and_later_characters_in_place`). A faint ↵ is painted at the end of such a line (`paint_rich_images`).
- Welcome-project text moved out of the interface translation files: ids and English in `assets/welcome/en.json`, built-in translations in `assets/welcome/fr.json` / `es.json`, a generated `assets/welcome/template.json`; language files keep an optional id-keyed `"welcome"` section and `Language::merged_with` joins a welcome-only file with the interface file of the same code. `sample::welcome_with` takes an id lookup. The interface template no longer lists the 49 welcome texts.
- i18n tests read sources with Unix line endings (Windows checkouts are CRLF).

## Neighbour strips (2026-12-01)

The Write page (Continuous, main pane, not Focus) shows a faded strip with the end of the previous document above the page and the start of the next one below it. Click one, Page Down at the very end / Page Up at the very start, or Ctrl/Cmd+Alt+Down/Up to read on. Order is `Project::neighbour_document` (binder order, crossing folders, skipping research and documents left out of the compile). Switched by `AppSettings.show_neighbours` (Settings > Preferences). The shell tests turn it off because the strips shift the page under fixed-position clicks.

## Readable project files (2026-12-01)

- Rich text on disk (`documents/*.rich.json`, `items/`, `snapshots/`) is written by `portmanteau-api/src/compact.rs`: one paragraph per line, a run with no marks or link as a bare JSON string, a paragraph that is a single such run with that string as its `content`, the document's sections keyed `body`/`synopsis`/`notes`, an empty synopsis/notes left out of the file. Reading accepts this and the old verbose serde form (the field names are unchanged; nothing was shortened). A change to one paragraph is now a one-line git diff. The manifest `project.json` and checkpoints are unchanged.
- Text is written as UTF-8 (never `\uXXXX`); U+0085, U+2028 and U+2029 are escaped so no editor splits a paragraph over two lines.
- `portmanteau_core::slugify` (one copy, was two) names files after titles: letters of every script stay ("Été à Kyoto" gives `été-à-kyoto`), words are joined by dashes, 48 characters at most, Windows-reserved names (`con`, `com1` …) get `-file`. Empty gives `slugify_or`'s fallback. It is used for document, item and snapshot files, the default project folder, the zip name and export file names. File names stay derived from titles (never compared across systems), so no Unicode normalisation crate was added.
- No interface text changed, so no language file or template needed updating; the welcome project is translated before it is saved and uses the same writer.


## Grammar panel (2026-12-01)

Research: of rust_grammar, grammarcraft, LingoTweaker, nlprule, grammaria, gramfr and Harper, only Harper (`harper-core` 3.x, Apache-2.0, 18k stars, wasm-capable) is a maintained, embeddable, offline checker; it is English only. LingoTweaker (Rust port of LanguageTool's rules, many languages) is the one to revisit for French and Spanish once it matures; Harper's language plug-ins (German, Slovak so far) may also arrive.

- `portmanteau_core::grammar::GrammarChecker`: wraps `LintGroup` (curated dictionary, dialect from the spelling language), spelling rule off, style kinds (Style, Enhancement, Readability, Redundancy) hidden unless asked. Issues are byte ranges. `grammar.check` command and `check_grammar` MCP tool share it (cached checker per language).
- The Write toolbar's Grammar button opens `ui/editor/grammar.rs`'s strip. The check runs on the whole document after a 0.6 s pause; a fix is applied only if the flagged words are still where the check saw them (`SpellAction::Replace` path, so marks are kept). Ignore is for the session.
- Not done: underlines in the text (the squiggle code takes one span list for spelling; grammar needs a second colour), a right-click menu on a flagged phrase, grammar in the inspector's synopsis/notes and in research notes, a per-rule off switch, project names exempted from rules, the browser build (the library should compile for wasm but the CI wasm job has not run on it yet), French and Spanish.
- Cost: the first open builds Harper's rules (about a second), a chapter checks in well under a second. harper-core adds about 100 crates to the build.

## 2026-12-21: comments are records (beta-reader review)

Breaking change, no migration (old comments are dropped): a text run's `comment` string is now
`comments`, a list of comment ids; `Document.comments` holds the records (author, date, text,
quote, replies, resolved); `Project.reviews` records review copies sent out.
