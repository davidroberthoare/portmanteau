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
