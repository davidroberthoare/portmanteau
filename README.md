# Portmanteau

**An all-in-one, friendly writing studio**: one place to plan, research and write a novel, screenplay, TV script or stage play, then get it out into whatever form you need: a Word file for an editor, a Final Draft file for a producer, an EPUB for e-readers, or a PDF laid out for print.

The aim is that a writer never has to juggle a notes app, a manuscript editor, a screenwriting program and a formatting tool. You keep your research and your story world beside the writing, bring existing work in from other programs, and publish from the same project.

It runs as a desktop program on Linux, Windows and macOS, and **in your web browser** with nothing to install.

The engine is written in Rust and the screens in React, packaged with Tauri. I'm building it for my own use and for fun, so it's unfinished, rough in places, and comes with no guarantees. It's not intended for commercial use.

Suggestions, bug reports and ideas are very welcome — open an issue.

![The Write view: the binder on the left, the page in the middle, document details on the right](docs/wiki-draft/images/view-write.png)

## Where it stands

Everything below works today unless it says otherwise. The [wiki](https://github.com/davidroberthoare/portmanteau/wiki) is the full user guide.

### Write

- One rich-text editor for prose and scripts. Paragraph styles (with "next style" rules, like Enter after a character cue giving dialogue) decide how things look; bold, italic, underline, strikethrough, highlight, borders, drop caps, side-by-side paragraphs (for an original and its translation), links and pictures are supported. Projects own their style sheets and you can edit them.
- Footnotes and endnotes, and comments on any stretch of text (with replies and "resolved") that never print.
- Screenplay, TV and stage formats, with dual dialogue and character-name suggestions from the story database.
- A paged view that shows each document as the compiled pages will really look, with real page counts.
- Split view, the editor pinned beside other pages, the previous and next documents shown around the page, and a distraction-free focus mode.
- Offline spell-checking (Canadian, British and American English, French, Spanish; Canadian is the default), offline English grammar checking and a personal dictionary.
- Find and replace in the open document, and across the whole project with options for case, whole words and regular expressions.

### Share and get feedback

![A reader's copy: the chapter with a comment beside it](docs/wiki-draft/images/sharing-reader.png)

- Send chapters, or the whole project, to a friend, beta reader or editor. Let them **only comment**, or **edit** and then tick which of their changes to keep. They need nothing installed: a copy opens in the browser or the app.
- Comment conversations carry on from round to round, and readers never see each other's.
- Send a file, or, with a small [sharing server](docs/sharing-server.md) on your own web host, a link: copies are encrypted before they leave, the reply comes back with one click, and you can stop sharing at any time.
- Working with an editor in Word: export with your comments, and bring their comments and replies back onto the same words.
- **Help › How sharing works** explains it all in plain language, offline.
- There is no live co-editing: two people do not type in one document at once.

### Plan and keep track

- Binder, corkboard and outline, all with drag-and-drop reordering; documents can be split and merged. Each has a synopsis, notes, status, label and word target.
- The outline, corkboard and story database can be printed or saved as CSV for a spreadsheet.
- A story database for characters, places, events and props, with tags, colours and notes. Type `@` in any note to link to an item or a research note; each item shows every place it appears.
- Research notes with attached files, pictures, links and source details. Research never goes into a compile.
- Snapshots and checkpoints, taken by hand or automatically as you write, with comparison, undoing a single change, and restore.
- Writing statistics and goals: daily and weekly targets, time spent, streaks, and a look at how your prose reads.
- A project page for title, author, genre, logline, contact details, cover picture and draft label.
- Themes (light, dark and others, or your own) that change how the app looks, never your exports.

### Bring work in

- Import Fountain, Final Draft (FDX), Word (DOCX), Markdown and plain text, with a review screen that shows how the file will be split into documents and how its styles map to yours before anything is added. Scripts come in as one document per scene.

### Get work out

- Export to PDF, EPUB, DOCX, Final Draft, Fountain, HTML, Markdown, plain text, or a project bundle. **File › Export project as zip…** saves the whole project (with its pictures and attachments) as one file for backup or sending, and **Open project zip…** brings one back.
- Compile everything, the contents only, scripts or prose only, front or back matter, or research. A project with both prose and scripts gets a file for each kind. TV and stage scripts can compile as one file per script.
- **Ebook and print:** EPUB for e-readers and a PDF with embedded fonts, in US Letter (the default), A4, A5 or the common trade paperback sizes, with title page, contents, headers and footers, scene numbering, facing-page margins and chapters starting on right-hand pages. Compile shows an EPUB in a pretend e-reader, as screens to turn or one long scroll (an approximate preview).
- Not there yet for publishing: bleed, crop marks and cover wraps.

### Everything else

- On the desktop your work stays on your own disk, in a plain folder of small files that you can back up or put under version control; in the browser it stays in the browser. No accounts, no telemetry.
- The desktop app writes over your project only when you save. It asks before closing with unsaved changes, and keeps a safety copy in case it stops unexpectedly.
- On the network, the desktop program checks GitHub for a newer version of itself (at most daily, and from **Help › Check for Updates…**). That sends nothing about you or your writing, and you can turn it off in Settings. It talks to a sharing server only if you set one up or open a shared link, and what it sends there is encrypted. The browser version keeps working offline once the page has loaded.
- A first launch opens a small **Welcome to Portmanteau** project with instructions and a sample of everything; after that the app reopens the last project you used.

## Install, or try it in your browser

- **In your browser:** open **https://davidroberthoare.github.io/portmanteau/app/** (the site's front page, with an introduction, is at https://davidroberthoare.github.io/portmanteau/). Your project is kept in the browser (see below). Nothing is uploaded unless you share by link.
- **On your computer:** download the file for your system from the [Releases page](https://github.com/davidroberthoare/portmanteau/releases): a `.deb` or `.AppImage` for Linux, a `-setup.exe` installer for Windows, and a `.dmg` for macOS (`aarch64` for Apple silicon, `x64` for Intel). The builds aren't signed with an Apple or Microsoft certificate, so macOS and Windows will warn the first time you open the app; `docs/releasing.md` explains how to get past that.
- **Updates:** from version 0.6.2 the desktop app shows an **Update available** button when a new version is out, and installs it when you say so, after checking the download's signature. Older copies need the new version installed by hand once. The browser version updates when you reload the page.

### The browser version

It's the same screens and the same Rust engine as the desktop app, compiled to WebAssembly and running in a background worker. That includes the PDF, EPUB and Word makers, spell-check and grammar, find and replace, import, versions and the Welcome project. How it is built: `docs/web-build.md`.

- Your project is saved **inside the browser** a moment after each change, and is there again when you come back on the same browser. Clearing the site's data removes it, so use **File › Export project as zip…** now and then as a backup; **File › Open project zip…** brings one back (a zip made by the desktop app opens here too, and the other way round).
- **Compile** downloads the finished PDF, EPUB, Word file and so on.
- Several projects can be kept (**File › Projects in this browser…**).
- Pictures and research attachments are kept with the project and travel in the zip. An attachment's **Open** downloads it, and pictures are added with **Insert › Image…** rather than by dropping them on the text.

## Translations wanted

The menus, buttons and messages, and the sample welcome project, can be shown in other languages, and the first launch picks your system's language when Portmanteau has it. French and Spanish are built in, but both are machine translations and need a native speaker's eye. **Help translating is one of the most useful contributions.** A language is a single JSON file; you don't need to program. In Settings choose *Interface language › Export template…*, fill in the translations, and either send the file as a pull request (it goes in `assets/languages/`) or open an issue and attach it. See [docs/localization.md](docs/localization.md) for the details, including how to try a file before sending it.

## Run from source

You need Rust, Node.js 22 and the [Tauri system libraries](https://tauri.app/start/prerequisites/).

```sh
cd tauri
npm ci
npm run tauri build -- --debug --no-bundle    # then run target/debug/portmanteau-desktop
npm test                                       # unit tests of the screens
```

`cargo test --workspace` tests the engine. I mostly develop and test on Linux, so Windows and macOS have had much less use.

To build the browser version you need the `wasm32-unknown-unknown` Rust target and `wasm-bindgen-cli` (the version in `Cargo.lock`), then `scripts/build-web.sh some-folder --release` and serve that folder with any static web server.

There is also a command-line tool and an MCP server that expose the same actions as the app:

```sh
cargo run -p portmanteau-cli -- commands      # list every command
```

The app's first interface, written with egui, is still in the repository (`cargo run`) but is no longer what gets released. The move to Tauri is recorded in `docs/tauri-migration.md`.

## Known gaps and what's next

- No tracked changes, and comparing versions works paragraph by paragraph, not word by word.
- Undo covers what you type; a deleted document can be brought back, but binder moves and renames can't be undone. Use Versions to go back further.
- No lists (bullets or numbering).
- PDF layout is solid but not a full typesetter. PDF carries web links, but not links between documents.
- Word exports have no cover picture and no page numbers in the contents, and print footnotes as endnotes.
- Word imports leave out tables and tracked changes.
- Grammar checking is English only, and the built-in fonts cover Latin alphabets only.
- No live co-editing or automatic sync. Sharing is by sending files or links.
- Ideas for later: bleed and cover wraps, per-document compile settings, selecting several documents at once.

More detail is in `docs/roadmap.md`; `docs/architecture.md` and `AGENTS.md` describe how the code is laid out.

## Built with, and thanks to

Portmanteau stands on a lot of open-source work. The main pieces:

- [Rust](https://www.rust-lang.org/): the engine.
- [Tauri](https://tauri.app/), [React](https://react.dev/) and [TipTap](https://tiptap.dev/) (built on [ProseMirror](https://prosemirror.net/)): the app, its screens and the editor.
- [Solar icons](https://github.com/saoudi-h/solar-icons) by 480 Design (CC BY 4.0): the interface icons.
- [krilla](https://github.com/LaurenzV/krilla): writes the PDFs, with embedded fonts.
- [zip](https://github.com/zip-rs/zip2), [roxmltree](https://github.com/RazrFalcon/roxmltree), [serde](https://serde.rs/), [chrono](https://github.com/chronotope/chrono), [regex](https://github.com/rust-lang/regex): file formats, data and search.
- [Harper](https://github.com/Automattic/harper) (`harper-core`): English grammar checking.
- [spellbook](https://github.com/helix-editor/spellbook) (Hunspell-format engine) and the [LibreOffice Hunspell dictionaries](https://github.com/LibreOffice/dictionaries): spell-checking.
- [Liberation fonts](https://github.com/liberationfonts/liberation-fonts) (SIL Open Font License) and [DejaVu Sans](https://dejavu-fonts.github.io/): the bundled typefaces.
- [wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) for running in the browser, and [minisign](https://jedisct1.github.io/minisign/) signatures for updates.
- File formats and tools I lean on for testing: [Fountain](https://fountain.io/), Final Draft's FDX, EPUB, [poppler](https://poppler.freedesktop.org/) (PDF checks) and [Calibre](https://calibre-ebook.com/) (ebook checks).

**App icon:** the typewriter drawing is `streamline-freehand:content-typewriter` from the **Streamline Freehand (free)** icon set by [Streamline](https://github.com/webalys-hq/streamline-vectors), found through [Iconify](https://icon-sets.iconify.design/streamline-freehand/), licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). I placed it on a rounded square and resized it. Full credits and licences for bundled files are in `THIRD_PARTY.md`.

## Licence

GPL-3.0-or-later — see `LICENSE`. Bundled fonts and dictionaries are listed in `THIRD_PARTY.md`.
