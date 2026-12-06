# Portmanteau on Tauri: the migration plan

Instructions for the agent that builds the Tauri version. The owner has decided
to move the desktop interface from egui to Tauri + HTML/CSS/TypeScript, on a
separate branch, until the new app matches or beats the egui one everywhere.
The design decisions below are **made**: follow them. Where something here is
genuinely unclear or turns out to be wrong in practice, stop and ask the owner
rather than choosing a different architecture.

Background, worth reading once: the spike in `experiments/tauri-shell/`
(its `README.md` has the findings and the analysis of screen-versus-PDF
fidelity). The spike proved the bridge, TipTap, real script styles and the
"Styles lab" features.

The owner is not a programmer. Report in plain language, say what was verified
and what was not, and keep the app building at every commit.

---

## 1. Branch and ground rules

- Work on a branch named **`tauri`**, created from `master`. Never commit to,
  merge into or rebase `master`. Never push without asking.
- Bring the spike and this document over from the spike branch first:
  `git checkout claude/tauri-vs-egui-architecture-b3znra -- docs/tauri-migration.md experiments/tauri-shell`
  (the spike is reference material; it is deleted at the end of phase 1).
- **Commits:** commit at the end of each numbered step in §8, with an imperative
  message, once the step's checks pass. (Owner: strike this line if you want
  to approve each commit yourself; then the AGENTS.md rule "commit only when
  asked" applies.)
- **The egui app keeps building** on the branch until the owner retires it
  (§8, phase 7). Touch `src/` only where this plan says so (moving shared code
  into crates). Do not add features to egui.
- Every rule in `AGENTS.md` §2 still holds, translated as follows:
  - "Rust + eframe/egui" becomes "Rust core + Tauri 2 shell + TypeScript UI".
  - "Command layer is authoritative": unchanged and even more important. The UI
    never holds domain logic and never touches project files.
  - "`--screenshot` must keep working" becomes "`npm run shots` must keep
    working" (§6).
  - "Never start dev servers or watchers" still applies to you. `npm run tauri
    dev` is for the owner. You verify with builds, unit tests and the e2e run,
    each of which exits. **One exception** (owner, 2026-12-06): a dev server may
    be run for a single bounded check on the `tauri` branch (a hard timeout of
    about 30 seconds, stopped by you, never left running, never at handoff).
  - "Every visible text goes through `tr()`" applies to TypeScript (§5.7).
  - "No network": unchanged, except the updater (§5.10).
- Ask the owner before any `sudo` command or any user-level toolchain install.

---

## 2. Toolchain

- **Node.js 22 LTS** (the machine has 18, which current Vite does not support).
  Install with `nvm` (user-level, no sudo) after asking. Pin it in `tauri/.nvmrc`.
- npm (not pnpm/yarn). Commit `package-lock.json`.
- Rust as in the workspace. Tauri 2, current minor.
- Linux system libraries are already installed (`libwebkit2gtk-4.1-dev` etc.).
  For the e2e tests (§6) `webkit2gtk-driver` is needed: ask the owner to
  `sudo apt install webkit2gtk-driver`, and `cargo install tauri-driver`.

---

## 3. Repository layout

```
app/
  Cargo.toml              root workspace; add "tauri/src-tauri" to members
  crates/                 unchanged core, plus portmanteau-config (§5.9)
  src/                    egui shell (until retired)
  tauri/
    package.json, vite.config.ts, tsconfig.json, .nvmrc, index.html
    src/
      main.tsx            entry
      api/                bridge (invoke wrapper), generated types, events
      app/                shell: layout, rail, top bar, status bar, menus, shortcuts
      editor/             TipTap schema, converters, plugins (spell, grammar, find,
                          mentions, next-style), toolbars
      views/              one folder per view (binder, corkboard, outline, …)
      components/         shared UI pieces (Button, Pill, PageHead, Dialog, …)
      i18n/               tr(), language loading
      theme/              tokens.css, palette → CSS variables
      state/              Zustand stores (view state only)
    src-tauri/            crate "portmanteau-desktop" (the new binary)
      src/main.rs, bridge.rs, assets.rs (asset protocol), config.rs
      tauri.conf.json, capabilities/
    tests/                Vitest unit tests live beside the code; e2e here
```

The spike's own `[workspace]` trick is **not** used: `tauri/src-tauri` is a
member of the root workspace so it shares `Cargo.lock` and versions.

---

## 4. Stack (decided)

| Concern | Choice | Why |
| --- | --- | --- |
| Shell | Tauri 2 | Small, uses the system web view, Rust backend |
| UI language | TypeScript, `strict` | Types catch mistakes early |
| UI library | **React 19** | Largest ecosystem; TipTap, dnd-kit and Radix are first-class |
| Build | Vite | Standard for Tauri |
| View state | **Zustand** | Small and plain; one store per area |
| Accessible primitives | **Radix UI** (menus, dialogs, popovers, tabs, select, tooltip) | Keyboard and screen-reader behaviour done right; unstyled |
| Styling | **CSS Modules + CSS variables** (no Tailwind, no CSS-in-JS) | Design tokens stay explicit; matches the theme files |
| Rich text | **TipTap 2** (ProseMirror) | Proven in the spike |
| Drag and drop | **dnd-kit** | Binder, corkboard, outline |
| Long lists | **@tanstack/react-virtual** | Binder and search results in big projects |
| Icons | **lucide-react** (ISC licence) | Replaces the painted glyphs in `src/icons.rs`; keep the same meanings |
| Rust → TS types | **ts-rs** | One source of truth for data shapes (§5.2) |
| Unit tests | **Vitest** | Converters, position mapping, stores |
| e2e and screenshots | **WebdriverIO + tauri-driver** | Drives the real app in the real web view |
| Dialogs, menus, updater | Tauri plugins: `dialog`, `updater`, `process`; menus via the JS menu API | Native look per OS |

Do not add other UI frameworks or component kits. A new npm dependency needs a
one-line reason in `docs/tauri/notes.md`.

---

## 5. Architecture decisions

### 5.1 The bridge

- One Tauri command, `execute(command, payload) -> ApiResponse`, as in the
  spike, but **async with `spawn_blocking`**, so export, import and page counts
  never freeze the window. The `Workspace` lives in `Mutex<Workspace>` in Tauri
  state.
- TypeScript calls go through one function in `tauri/src/api/`, typed per
  command:
  `api.documentGet({ id })`, `api.documentUpdate({...})`, …, generated or
  hand-written thin wrappers over `execute`. No view calls `invoke` directly.
- A few **desktop-only** Tauri commands live in `src-tauri` (not in the API
  crate), because they are about the machine, not the project: app settings
  load/save (§5.9), start-up environment for test runs (§6), and window
  state. Everything about a project is an API command.
- **New behaviour is still an API command first** (match arm, catalogue entry,
  MCP tool where agents should use it, AGENTS.md §7 row, test), then UI.

### 5.2 Types shared with Rust

- Add `ts-rs` to `portmanteau-core` and `portmanteau-api` behind a cargo feature
  `ts`. Derive `TS` on every type that crosses the bridge (`RichDocument`,
  `Document`, `ElementStyle`, `StyleSheet`, `ApiResponse`, list rows, …).
- `cargo test --features ts export_bindings` writes them to
  `tauri/src/api/types/`. A test fails if the committed files are stale (same
  pattern as the language template).
- Where a command builds an ad-hoc `json!` reply, give it a named struct so it
  can have a type.

### 5.3 Change notifications

- Add `revision: u64` to `Workspace`, incremented wherever `self.dirty = true`
  is set today (about 33 places; a helper `fn touch(&mut self)` replaces them).
- After each command the bridge compares revisions and, if it moved, emits a
  Tauri event `project-changed { revision, command }`.
- Views subscribe and re-fetch what they show. The editor reloads its open
  document only if the change did not come from itself (it remembers the
  revision its own save produced).
- This is what makes MCP-style edits, search-and-replace and restores show up
  live.

### 5.4 The editor

- **Schema mirrors `RichDocument` exactly** and allows nothing the model cannot
  hold:
  - `paragraph` with attribute `styleId` (rendered `data-style`);
  - marks: `bold`, `italic`, `underline`, `strike`, `link` (href);
  - inline nodes: `hardBreak`, `image` (atom; all `ImageObject` fields as
    attributes), `note` (atom; holds a `RichDocument` in an attribute, edited in
    a popover with its own small editor).
  - Paste is filtered through this schema (TipTap does this once the schema
    is strict; add a test that pasting HTML with headings and lists yields
    paragraphs).
- **Converters** `toTipTap(RichDocument)` and `fromTipTap(doc)` in
  `editor/convert.ts`. Round-trip test over fixtures: a Rust test writes every
  document of `Workspace::demo()` and the welcome project to
  `tauri/tests/fixtures/*.json`; Vitest checks `fromTipTap(toTipTap(x)) == x`.
- **Saving:** extend `document.update` with `content` (a full `RichDocument`),
  and rich `synopsis` / `notes`, rather than adding a new command. The editor
  sends the whole document 600 ms after typing pauses, and immediately on blur,
  document switch and window close. One open document is small; do not build
  diff/patch sync.
- **Undo:** TipTap's history owns typing undo inside a document. Snapshots and
  checkpoints stay as they are. `src/history.rs` is not ported.
- **Styles come from Rust** (one source of truth): add command
  `style.css {sheet}` that returns CSS for a style sheet, generated by the same
  code as `portmanteau-export/src/web.rs`, scoped as
  `.pm-editor p[data-style="<id>"]`, using `calc(N * var(--pt))` for every
  point value. The editor sets `--pt` from the zoom level. Add
  `font-kerning: none; font-variant-ligatures: none` so line breaks track the
  PDF (see the spike README analysis). The page width is the paper width in
  points; left and right padding are the sheet's margins.
- **Next style:** Enter at the end of a paragraph applies the style's
  `next_style` from the project's sheet; Tab and Shift+Tab cycle script
  elements as the egui script editor does (check `src/ui/editor/script.rs` for
  the exact rules and keep them).
- **Character-name completion** in scripts, `@` mentions, links (Ctrl/Cmd+K,
  Ctrl/Cmd+click to follow, only http/https to the system opener), pictures
  (insert, paste, drop, resize via `document.picture`): port behaviour from
  `src/ui/editor/` and `src/ui/mention.rs`.
- **One fixed formatting toolbar** above every rich field (replaces egui's mix
  of floating popup and fixed toolbar): marks, paragraph style select, link,
  picture, note. Small fields (synopsis, database notes) get a compact version.
- **Pictures** are shown through a custom URI scheme `pm-asset://<asset_id>`
  registered in `src-tauri/assets.rs`, resolved by the API's own asset path
  checks. The web view never gets a file path and the Tauri `fs` plugin is not
  enabled.

### 5.5 Positions (the trap)

Rust reports text positions as **byte offsets within a paragraph** (grammar
issues, find results) or character offsets (`note.add`). JavaScript strings
count **UTF-16 units**, and ProseMirror counts its own positions. Put all
conversion in `editor/positions.ts`:
`{paragraph, byte} → pmPos`, `{paragraph, char} → pmPos`, and back, with tests
on accented letters, emoji, hard breaks, images and notes. No other file
converts positions.

### 5.6 Spelling, grammar, find

- Web view spell-check is **off** (`spellcheck="false"`); results would differ
  per OS.
- Add command `spell.check {id | text, language}` returning misspelled ranges
  per paragraph, and `spell.suggest {word, language}`, using
  `portmanteau_core::spell` (spellbook, already bundled). Grammar uses the
  existing `grammar.check`.
- Both become **ProseMirror decorations**: red wavy underline for spelling,
  blue double underline for grammar (as in the spike's Styles lab). Clicking a
  marked word opens a popover with suggestions, Ignore and Add to dictionary.
  This is an improvement over egui, which shows grammar only in a side strip;
  keep a strip (step through all issues) as well.
- Checking runs on the changed paragraphs only, after a 0.6 s pause.
- Find and replace: the find bar highlights with decorations and works in
  every mode; the Search page calls `search.find` / `search.replace` as today.

### 5.7 Interface language

- `tauri/src/i18n/`: `tr("English text")` and `trf("text {name}", {name})`,
  reading the same `assets/languages/*.json` files and the same user
  `languages` folder (found via the desktop config command).
- Extend the template generator (`UPDATE_LANGUAGE_TEMPLATE=1 cargo test
  the_template`) to also scan `tauri/src/**/*.{ts,tsx}` for `tr("…")`/`trf("…")`,
  so there is one template for both shells. `used_in` names the `.tsx` file.
- Native menus are built in TypeScript with the JS menu API so they use the
  same `tr()`.

### 5.8 Look and theme

- Keep the visual language: light, warm-gray chrome, soft-white paper,
  bundled Liberation and DejaVu fonts via `@font-face` (never system fonts).
  Read `docs/ui-style-guidelines.md`.
- `theme/tokens.css` holds spacing, radius, type scale. Colours are CSS
  variables filled from the palette JSON (`src/theme/palette.rs` is the
  reference; the theme files in the user's `themes` folder load unchanged).
- Layout stays recognisable: top bar, left rail, binder, centre, inspector,
  status bar. Panels resize by dragging and remember their width.

### 5.9 App settings

- Move `AppSettings` file handling (`src/settings.rs`, `src/theme/files.rs`,
  `src/i18n/files.rs`: paths, load, save) into a new crate
  **`crates/portmanteau-config`**. The egui shell uses it through a re-export,
  so both shells read the same `config.json`.
- `src-tauri` exposes `config_get` / `config_update` commands. Settings that
  belong to a project stay in project commands.

### 5.10 Packaging, updates, releases

- Use the **Tauri bundler** (AppImage and .deb; NSIS on Windows; .dmg on macOS)
  and **`tauri-plugin-updater`**, which verifies a signature with its own key
  pair. This replaces `crates/portmanteau-update` (including its `install.rs`)
  and `src/update.rs` for the Tauri app. The owner generates the key (`npm run tauri signer generate`) and
  stores the private key as a GitHub secret; you never see it.
- The rules of the current updater stay: talks only to GitHub, sends nothing
  about the writer, can be switched off in Settings, never installs without the
  writer saying yes.
- A new workflow `release-tauri.yml` using `tauri-apps/tauri-action`. It runs
  only on tags `tauri-v*` until the switch-over, so `master` releases are
  untouched. Add a `tauri` job to `ci.yml` (build, `cargo test`, `npm test`).
- Rewrite `docs/releasing.md` for Tauri on the branch.

### 5.11 Web build (later)

Not before phase 7. Keep it possible: the only module that knows about Tauri
is `tauri/src/api/`. Later a `portmanteau-wasm` crate exposes the same
`execute` to the browser and `api/` picks the transport.

---

## 6. Verification (replaces `--screenshot`)

Run before every commit:

```sh
cargo build --workspace
cargo test --workspace
cargo test -p portmanteau-api --features ts   # types in tauri/src/api/types are current
cd tauri && npm run typecheck && npm test && npm run build
npm run tauri build -- --debug --no-bundle
npm run shots          # once §8 step 1.6 exists
```

- `npm run shots` runs WebdriverIO through `tauri-driver` against the debug
  binary and saves PNGs to `shots/tauri/` (git-ignored). It reads the same
  environment variables as the egui screenshot mode (`PORTMANTEAU_VIEW`,
  `PORTMANTEAU_DOC`, `PORTMANTEAU_THEME`, `PORTMANTEAU_LANG`,
  `PORTMANTEAU_PROJECT`, …) through a desktop command at start-up, and test
  runs never write the writer's config.
- One scripted shot per view plus the Styles lab equivalents. **Look at the
  PNGs** for every screen you touched; a blank or broken screen is a failure.
- UI bugs get a failing e2e or Vitest test first (the old "failing kittest
  first" habit).
- Performance check per phase: open a 100,000-word document (generated by a
  test helper) and confirm typing stays smooth; note anything slower in
  `docs/tauri/notes.md`.

---

## 7. What to improve on the way (decided)

Take these "better ways"; anything else, copy the egui behaviour.

1. Native OS menus, file dialogs and window chrome.
2. Spelling and grammar underlined in the text, with a click popover (§5.6).
3. One fixed formatting toolbar for all rich fields (§5.4).
4. Find bar works in every editor mode.
5. Drag and drop everywhere it is natural: binder (already), corkboard
   reorder, outline rows, pictures into text.
6. Live updates from other edits (§5.3).
7. Proper keyboard navigation and screen-reader labels on all controls
   (Radix gives most of it).
8. Text styles applied by CSS generated from the project's own style sheets,
   so a style edit in Settings restyles the open document instantly.
9. The Styles lab features as **new model features**, each only after its PDF
   drawing exists (the screen must not promise what the export cannot do):
   highlight, inline border, paragraph border, drop cap, parallel text. These
   come in phase 6; each one is a model field, an API change, CSS, PDF code,
   HTML/EPUB/DOCX output and a test.

Keep the Paged view read-only and drawn from the real PDF layout (§8 step 4.2).

---

## 8. Phases and steps

Each step ends with the checks in §6 and a short entry in `docs/tauri/notes.md`
(what was built, what was verified, what was not).

### Phase 0: inventory

0.1 Create the branch, bring over the spike and this document (§1).
0.2 Write **`docs/tauri/parity.md`**: a checklist of every egui feature, built
    by reading `src/` file by file (views, panels, menus, shortcuts, modals,
    toasts, env-var dev aids, settings tabs, editor behaviours). One line per
    feature with its source file. This list is the definition of "done"; tick
    items as the Tauri app reaches them, and add a "better" note where §7
    changes the behaviour. Show it to the owner before phase 1.

### Phase 1: skeleton you can write in

1.1 Scaffold `tauri/` (§3, §4), add `src-tauri` to the workspace, async bridge
    (§5.1), app icon from `assets/icon/icon.png`.
1.2 `ts-rs` types (§5.2) and the typed `api/` wrapper.
1.3 `revision` and `project-changed` events (§5.3).
1.4 Shell layout: top bar, rail, binder (read-only tree), centre, inspector
    placeholder, status bar with word count. Theme tokens and fonts (§5.8).
1.5 Project new / open / save / save as with native dialogs; the welcome
    project on first launch; recent projects.
1.6 Prose editor with the strict schema, converters and round-trip tests,
    `document.update` with `content`, debounced save, `style.css` (§5.4).
    Then `npm run shots` (§6).
1.7 Delete `experiments/tauri-shell/`.

### Phase 2: the editor, complete

2.1 Scripts: styles, next-style and Tab rules, character completion, dual
    dialogue as the model holds it.
2.2 Formatting toolbar, links, pictures (`pm-asset://`), notes popover.
2.3 Positions module (§5.5) with tests.
2.4 Spelling and grammar (§5.6), `spell.check` / `spell.suggest` commands.
2.5 Find bar and replace; `@` mentions; editor tabs and split
    (`src/ui/editor/tabs.rs`, `neighbours.rs`) if egui has them.
2.6 Synopsis and notes fields, inspector tabs.

### Phase 3: structure views

3.1 Binder: full context menu, drag and drop (`document.move` with
    `parent`/`index`/`before`), create, delete with undo toast, collections.
3.2 Corkboard. 3.3 Outline. 3.4 Research (attachments through the API only).
3.5 Database (items, tags, links, appearances). 3.6 Search page.
3.7 Project page. 3.8 Versions: snapshots, checkpoints, diff with per-change
    revert, activity chart. 3.9 Stats window and writing activity.

### Phase 4: output and settings

4.1 Compile view: format cards, settings, export (always through `export.run`).
4.2 Paged preview: add command `export.layout {scope, settings}` returning the
    `pdf_layout` pages as JSON (positioned text runs, pictures, page sizes,
    the same data `src/ui/preview.rs` draws). Render pages as SVG. Clicking a
    paragraph opens it in the editor. Used by Compile, Settings and the
    editor's Paged mode.
4.3 Settings: preferences, style sheets editor (live, via `style.css`),
    appearance and themes, interface language, spelling language.
4.4 Import with the review step (`document.import_preview`).
4.5 Command desk (the JSON console).

### Phase 5: finish

5.1 Every text through `tr()`; template regenerated; French and Spanish
    updated.
5.2 Native menus and every keyboard shortcut from the parity list.
5.3 Accessibility pass (keyboard-only walk through every view).
5.4 Crash recovery and autosave behaviour (`src/recovery.rs`).
5.5 Packaging, updater, `release-tauri.yml`, `docs/releasing.md` (§5.10).
5.6 Wiki drafts (`docs/wiki-draft/`) and `README.md` updated for the Tauri app
    on the branch (published only at switch-over).

### Phase 6: new formatting features

One at a time, in this order, each complete through every exporter (§7 item
9): highlight, inline border, paragraph border, drop cap, parallel text.

### Phase 7: switch-over (owner's decision, not yours)

When every line of `parity.md` is ticked, report to the owner. Only on their
word: remove `src/` and the egui dependencies, make the Tauri binary the
`portmanteau` binary, rewrite `AGENTS.md` and `CLAUDE.md` for the new stack,
merge into `master`. Then the web build (§5.11).

---

## 9. Things that already cost time (read before starting)

- **Stale CLI**: a plain `cargo build` leaves the CLI stale; use
  `cargo build --workspace`.
- **Byte versus UTF-16 offsets** (§5.5). Every grammar or find bug in a
  browser editor starts here.
- **WebKitGTK is the weakest web view.** Test on Linux first; avoid CSS and JS
  newer than Safari 17 supports. No `text-wrap: pretty`, no CSS anchor
  positioning, no View Transitions.
- **No backwards compatibility**: project files may change shape freely; no
  migrations.
- **Big documents**: never re-render the whole editor from React state on each
  keystroke. TipTap owns its document; React only receives word counts and
  selection state, throttled.
- **Do not start background services**; every check must exit.
- **Missing glyphs**: load DejaVu Sans as a fallback font in every
  `font-family` list.
