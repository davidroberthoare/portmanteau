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
