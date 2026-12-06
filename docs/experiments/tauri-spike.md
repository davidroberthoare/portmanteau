# Experiment: a Tauri shell with a simple editor

A throwaway spike, so the owner can see and feel a Tauri + HTML version on
Linux before deciding whether to move the interface off egui. Aim to finish in
one session. Nothing here replaces or changes the current app.

## Ground rules (override AGENTS.md for this spike only)

- Work only inside `experiments/tauri-shell/`. Do not edit any other file,
  the root `Cargo.toml` or `Cargo.lock`, or the existing crates.
- The `tr()`, wiki and README rules do not apply: this is throwaway code.
- Give `src-tauri/Cargo.toml` its own empty `[workspace]` table, so the main
  workspace and its build are untouched. Depend on the existing API crate by
  path: `portmanteau-api = { path = "../../../crates/portmanteau-api" }`.
- Add `experiments/tauri-shell/.gitignore` with `node_modules/`, `dist/` and
  `src-tauri/target/`.
- Do not leave a dev server or app running. Verify with a build (below); the
  owner launches the app.
- Ask the owner before any `sudo` command.

## Prerequisites (Debian/Ubuntu, from the Tauri 2 docs)

```sh
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Plus Node.js LTS with npm, and Rust (already present).

## Stack

- Tauri 2, Vite, plain TypeScript (no React or other framework).
- Editor: TipTap (`@tiptap/core`, `@tiptap/starter-kit`,
  `@tiptap/extension-underline`). It is built on ProseMirror.

## What to build

1. **Rust side**: one Tauri command,
   `execute(command: String, payload: serde_json::Value) -> ApiResponse`, which
   calls `Workspace::execute` on a `Mutex<Workspace>` held in Tauri state and
   started with `Workspace::demo()`. No other Rust logic.
2. **Window layout**: a left list of documents (`document.list`), the editor in
   the middle, and a slim top bar with the project title, a Save button and a
   word count.
3. **Loading**: clicking a prose document calls `document.get`. Convert its
   `content` (`RichDocument`: paragraphs → inline runs with marks
   `Bold`/`Italic`/`Underline`/`Strikethrough`) to TipTap JSON. Show pictures
   and notes as a small grey placeholder. Script documents show the message
   "Scripts are not in this spike".
4. **Saving**: Save sends the editor's plain text to `document.update`
   (`{"id":…,"text":…}`). That command only takes plain text, so styles are
   lost on save. That is known and acceptable here; do not add commands.
5. **Look**: light, quiet, close to `src/theme.rs` (warm-gray chrome,
   soft-white paper column of about 650 px). Load `assets/LiberationSerif-*.ttf`
   with `@font-face` for the text.
6. Bold, italic and underline work from Ctrl+B/I/U and from three toolbar
   buttons.

## Verify

```sh
cd experiments/tauri-shell
npm install
npm run tauri build -- --debug --no-bundle
```

The build must succeed with no errors. Write `experiments/tauri-shell/README.md`
covering:

- how to run it: `npm run tauri dev` for live editing, or the built binary in
  `src-tauri/target/debug/`;
- findings: build time, binary size, memory use while running (if measured),
  anything awkward (WebKitGTK quirks, the Rust↔JS boundary, the TipTap mapping).

## For the owner to try by hand

- Typing feel, selection, copy/paste, undo/redo, Ctrl+B/I/U.
- Whether spell-check underlines appear (WebKitGTK may need them switched on).
- Paste a long chapter several times over: does typing stay smooth?
- Window resizing, font rendering, startup time compared with the egui app.
