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
