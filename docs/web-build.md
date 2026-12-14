# Web build of the Tauri app — scope

Written 2026-12-14. Status: **built the same day, including step 3 (pictures and attachments).**
Replaces phase 4 (egui/WebAssembly) of `release-and-updates-plan.md`; `pages.yml` now publishes
this version.

## What exists

- `tauri/src/api/transport.ts` and `dialogs.ts`: the seam. Desktop is the default; the web entry
  `tauri/src/web/main.tsx` installs the web versions before the app starts.
- `crates/portmanteau-web`: `Engine` (wasm-bindgen) over a plain-Rust `Core` that mirrors what
  `bridge.rs` does (settings, welcome project, reply shape). Tested natively.
- `tauri/src/web/worker.ts` owns the engine and writes the project (as a zip) and the settings to
  IndexedDB 0.7 s after each change; `client.ts` is the page's transport (uploads, downloads,
  change events, the writer's own themes and languages in local storage).
- `scripts/build-web.sh <dir> [--release]`, `vite.web.config.ts`, `web.html`; `pages.yml` builds
  it on `v*` tags and on demand; the `web` CI job builds it on every push.
- Open a project = pick a zip (`Open project…` and `Open project zip…` are the same here); Save as
  and Export zip download one; compiled files download.

## Pictures and attachments (step 3, done)

A project with no folder keeps them in `Workspace.memory_assets` (also what the zip carries). `portmanteau_export::set_memory_assets` mirrors them for the exporters (`load_picture` and the EPUB cover read from it when there is no folder). `image.add`, `project.set_cover` and `research.attach` take base64 `data` in that case (the page reads a picked file and sends it); the page turns the core's files into object URLs (`assetUrl` in the transport) for the editor and research previews. The desktop is unchanged unless `allow_memory_files(true)` is called, which only the web core does.

## Project list and browser tests (done)

Each project is stored under its own id (`project:<id>`, with an `index` and `current` in IndexedDB); the worker saves the open one after each change and before a switch. File › Projects in this browser… lists them (open, remove). `tauri/e2e/web.mjs` drives headless Chrome through the built site (Welcome project, typing and reload, two projects, PDF and zip downloads, a picture); the `web` CI job runs it. Locally: `CHROME_BIN=/usr/bin/chromium node e2e/web.mjs <built site folder>`.

## Not done

- Dropping a picture file on the text (only research notes take dropped files).
- Drag and drop of files, native-style dialogs (the browser's own confirm is used).


## In plain language

The same app, opened from a web address with nothing to install. Your projects live in the
browser's own storage on that computer; **Save as .zip** and **Open .zip** move them in and
out (the same `.portmanteau.zip` files the desktop app makes). Everything that can run offline
runs in the page: editing, corkboard, outline, search, spelling, grammar, version history,
and export to PDF, EPUB, DOCX, Fountain and the rest. Nothing is sent anywhere.

## Why it is feasible

- The React app only talks to Rust through **one file**, `tauri/src/api/index.ts` (plus
  `dialogs.ts` and `events.ts`). Views never call Tauri themselves.
- Every project action is a command on one door (`execute(command, payload)`), already a
  JSON-in, JSON-out call.
- `portmanteau-core`, `-api`, `-export` (PDF included) and `-import` already compile for
  `wasm32-unknown-unknown`; CI checks it on every push.
- Saving is already split into pure steps (`storage::package_files`, `project_from_files`) and
  there are zip pack/unpack commands, so "project in browser storage" is an adapter.

## The shape of it

```
React app (same code as desktop)
   └─ api/index.ts   picks a transport at start-up
        ├─ tauri transport   (today: invoke + native dialogs + events)
        └─ web transport     (new)
              └─ Web Worker running  portmanteau-web.wasm
                    = Workspace::execute + the settings/theme/language helpers
```

- **New crate `crates/portmanteau-web`** (wasm-bindgen): `execute(command, payload_json)`,
  plus what `bridge.rs` does for settings, themes, languages and recovery, implemented on
  an in-memory file map instead of folders. Domain logic stays in `-api`; this crate is glue
  only, like `bridge.rs`.
- **A Web Worker** hosts it, so PDF export, grammar and big searches never block typing. The
  transport is a small promise-over-`postMessage` client; replies keep the existing `Reply`
  shape (revision and all), so autosave and the reload guard need no change.
- **Events** (`project-changed`) become an in-page emitter: the transport fires it after any
  reply whose revision moved.

## What changes, piece by piece

| Area | Desktop | Web |
|---|---|---|
| Commands | `invoke("execute")` | worker `postMessage` |
| Project storage | a `.portmanteau` folder | IndexedDB: the `package_files` map, saved on the same autosave cadence; a list of projects in the browser |
| Open / Save as | native folder dialog | project picker (from browser storage) and **zip** upload / download |
| Export, compile | writes to a folder, then opens it | the worker returns bytes, the page downloads the file |
| Images, research attachments | files under `assets/` via `std::fs` | stored as files in the same map (needs the asset paths in `-api` moved behind the pure file-map layer; the one real core change) |
| Settings, themes, user languages, custom words | `config.json` and folders | IndexedDB (or localStorage for settings) |
| Pick a file / image / zip | native dialog | `<input type=file>` and drag and drop |
| Confirm / quit-with-unsaved | native message dialog / window close | in-page dialog; `beforeunload` prompt |
| Window title | window API | `document.title` |
| Open a link | system opener | `window.open` (http/https only, as now) |
| Crash recovery | autosave file beside the project | the IndexedDB copy *is* the recovery copy |
| Updates, "open written file", MCP | present | none (a reload is the update; no MCP server) |
| Spelling, grammar, i18n | in the binary | in the wasm and bundle; fetch dictionaries on demand to keep the first load small |

## Work packages

1. **Transport seam (about 1 day).** Turn `api/index.ts`, `dialogs.ts` and `events.ts` into an
   interface with the Tauri implementation behind it; choose by `window.__TAURI_INTERNALS__`.
   No behaviour change on desktop; `npm test` and the desktop e2e must stay green.
2. **`portmanteau-web` crate and worker (1–2 days).** `execute` over wasm in a worker, with
   timing and size measured (grammar's Harper and the spelling dictionaries decide the
   download size; lazy-load them if the wasm is over about 15 MB).
3. **Files as a map (1–2 days).** Move image and research-attachment handling from `std::fs`
   to the pure file-map layer so one code path serves disk and browser. Tests run on the
   in-memory version.
4. **Browser storage and the project picker (1–2 days).** IndexedDB project store, project
   list, autosave, recovery, zip in and out, downloads for export.
5. **Dialogs and file inputs (1 day).** HTML dialogs for confirm, quit and pickers.
6. **Build and publish (1 day).** `scripts/build-web.sh` for the Tauri front end (`vite build`
   plus `wasm-pack`/`wasm-bindgen`), `pages.yml` switched to it on `v*` tags, the intro page
   in `web/site/` updated, a CI job that builds it, and a headless-browser smoke test (open the
   welcome project, type, export a PDF) as the end-to-end check.

About **6–8 working days**, in that order. Each step leaves desktop working; the web build is
usable from step 4.

## Decisions for the owner

- **Single-user, one browser.** Projects stay in that browser's storage. Clearing site data
  deletes them, so the page should nag gently to download a zip (a banner after the first
  edit, and **Download backup** in the File menu). Is that acceptable?
- **Where it lives:** the same GitHub Pages site (`/app/`), with the intro page at the root.
  The URL does not change.
- **Scope of the first web release:** everything above except MCP and updates. Pictures and
  attachments land with step 3; if you prefer to ship a first version without them, steps 3
  can follow.

## Risks

- **Download size and start-up time** of the wasm (grammar, dictionaries, PDF). Mitigation:
  lazy-load, compress, measure at step 2.
- **Browser storage limits** with many large pictures; handle by showing usage and the zip
  backup.
- **Safari and iOS quirks** (IndexedDB eviction after a week of inactivity on iOS). The backup
  banner matters most there.
- **`getrandom` and time** on wasm: already solved for the libraries (`wasm_js` backend,
  `web-time`); the new crate must keep to it.
