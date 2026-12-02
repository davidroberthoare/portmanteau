# Release notes

The newest section is used as the body of the GitHub release. Start each release
with a line `## vX.Y.Z` (matching `version` in the top-level `Cargo.toml`).

## v0.5.0

Easier reading while you write, and project files you can read (and diff) by eye.

- **Project files are written differently (breaking).** Rich text in a project folder (`documents/*.rich.json`, `items/`, `snapshots/`) now has one paragraph per line, plain text as a bare string, and empty synopsis and notes left out, so a change to one paragraph is a one-line git diff. Accents and other scripts are stored as themselves, not as `\uXXXX`. **Projects saved by 0.4.0 or earlier still open and are rewritten in the new form on the next save; once saved by 0.5.0 they can no longer be opened by an older version.** Keep a copy (or a `.zip` from File › Pack) of anything you still need in 0.4.
- **File names keep your letters (breaking).** Files in a project folder, zip and exports are named after titles in every script ("Été à Kyoto" becomes `été-à-kyoto`; Cyrillic, Greek, Chinese and so on are kept instead of being dropped). A document whose title used non-ASCII letters is saved under a new file name; the old file is removed on save.
- **Read on into the next or previous document.** A faded strip above and below the page shows the end of the previous document and the start of the next one (in compile order, across folders). Click it, press Page Down at the very end or Page Up at the very start, or Ctrl/Cmd+Alt+Down/Up. Switch it off in Settings › Preferences.
- **Split view in Write.** A second editor beside the first, with its own document and caret.
- **Script cues.** Accepting a suggested character name moves straight to the dialogue line. The new-character form selects its name and saves on Enter.
- **The website** has a landing page at the site root, with the browser app under `/app/`.
- Known: grammar checking is not here yet (next).

## v0.4.0

A big one: scripts and books both get new ways to write, and the browser version catches up.

- **Dual dialogue (scripts).** Put the cursor in a character cue and press **Dual**: that speaker now talks at the same time as the one above. It is tinted in the editor and set side by side in the PDF, Word, HTML/EPUB and plain-text output. Fountain (`NAME ^`) and Final Draft dual dialogue now import and export.
- **Footnotes and endnotes (prose).** **Insert › Footnote** (Ctrl+Alt+F) puts a numbered marker in the text and opens a small window for the note; click a number to edit it again. Notes print as endnotes at the end of each chapter in every format. In a PDF you can choose real **footnotes at the foot of the page** (Compile › Notes). EPUB notes are tappable and open as popups in e-readers (checked with epubcheck). Word footnotes and endnotes, and Markdown `[^1]` notes, import as notes.
- **Scripts import as scenes.** A Fountain, Final Draft, Word or text script now comes in as one document per scene, titled by its scene heading, so the Corkboard and Outline are useful at once. A scene also ends after a transition such as `CUT TO:`; an opening `FADE IN:` stays with the first scene, and Fountain acts become an act line on their first scene.
- **Import into any folder.** **Add to** now lists every folder, sub-folders indented, so scenes can go straight into a Part or Act.
- **Import more things.** Markdown (`.md`) files import (headings become chapters; bold, italic and web links are kept). Word files keep their web hyperlinks and PNG/JPEG pictures. A **Characters from scripts** button on the Database page (and a checkbox in the import review) adds a character for every speaker in a script's cues.
- **New projects start with something to write over.** A new novel has Copyright, Dedication, Acknowledgements and About-the-author pages with blanks to fill in; a new film, TV or stage project starts with a Scene One showing `FADE IN:`, a scene heading and an action line.
- **Publishing.** PDF web links are clickable. Contents has new options: entry wording (as headings, titles or numbered), a **List in Contents** switch for each document, and clickable entries in a PDF. Prose title pages print your contact lines. The EPUB passes epubcheck (an empty compile used to be rejected).
- **Compare versions, one change at a time.** Compare now works paragraph by paragraph, and each changed run has **Undo this change**, which puts back just those paragraphs and keeps the rest.
- **Undo for deleted documents.** **Edit › Undo** (or Ctrl+Z when you are not typing) brings back a deleted document and everything inside it.
- **Picks up where you left off.** Each saved project remembers its screen, document, zoom, Paged/Continuous choice, inspector tab and cursor position. New and Open now ask to save first when the open project has unsaved changes.
- **Fixed folders stay fixed.** Draft, Research, Front Matter and Back Matter can no longer be renamed from the folder page or the Corkboard. (If you renamed one in an earlier version, rename it back by hand.)
- **Search matches straight and curly quotes**, so `don't` finds `don’t` in Word-imported text.
- **The browser version imports manuscripts** (File › Import or drop a file on the window), saves to the browser every few seconds while you work, and says plainly when something needs the desktop app (pictures, attachments, file dialogs).
- **Mac downloads are now a `.dmg`** (drag Portmanteau to Applications). If you run the app from a downloaded folder, updating says to drag it into Applications first.
- Known: Word files get footnotes printed as endnotes (not real Word footnotes); notes have plain text only; the browser version has no pictures or research attachments yet.

## v0.3.4

(Version 0.3.3 was tagged but its Windows build failed, so it was never published; everything in it is in this release.)

- **Styles, checked end to end.** Every style now has All caps, Bold, Italic, Underline and Strikethrough alongside font, size, spacing, indents and alignment, and each one shows up in the editor, the preview and PDF, Word, EPUB and HTML. (The old duplicate "Display uppercase" switch is gone.) Compile shows only All caps for the plain-text formats, which have no fonts or pages. Settings › Display has a new **Editing** switch: new-project defaults, or **This project**, where styles imported with a Word file now appear and can be edited, renamed or removed.
- **Chapter titles follow your style.** The title at the top of a chapter in the editor now uses your Chapter heading style, and chapter headings honour capitals in every format.
- **Show title in compile.** Each document has a switch (in the inspector) for whether its title prints. Front and back matter start with it off; a chapter can start without a title.
- **Front Matter and Back Matter are fixed folders**, like Draft and Research: they can't be renamed, moved or deleted, and anything inside them is placed at the front or back of the book (EPUB used to put it at the end).
- **Contents placement.** Compile › Contents has **Place after**: straight after the title page, or after any front-matter page. Word exports now start a new page after the Contents and for each front-matter page.
- **Spelling is much faster**, and the panel is one compact line: step through the misspelled words, pick a fix, Ignore or Add to dictionary. Names from your Database are never flagged, and curly apostrophes (Weren’t) are no longer reported.
- **Writing fixes.** Tab and Shift+Tab work in the writing fields. Manual line breaks (Shift+Return) no longer shift the cursor and the letters after them, and a faint ↵ shows where they are. Word imports keep bold, italic and underline that come from the file's styles.
- **Smaller things.** Pasting a picture from the clipboard into a research note attaches it. The header and footer boxes are equal in size and the left-hand / right-hand page buttons sit on the right sides. "Pin writing" is now **Show Editor / Hide Editor**.
- **Translators:** the sample welcome project's text now has its own files, separate from the interface texts (Settings › Preferences has **Export welcome template…** and **Export this welcome text…**). Texts are keyed by id, so rewording the English no longer loses a translation. The French and Spanish welcome projects moved over unchanged.
- Known: Search treats straight and curly quotes as different characters, so searching `don't` will not find `don’t`.

## v0.3.2

- **Portmanteau speaks more languages.** French and Spanish are built in; choose one in Settings › Preferences › Interface language and the whole interface switches at once. They are machine translations for now, so a native speaker's corrections are very welcome.
- **First launch.** The app reads your computer's language and uses it when it has it; otherwise a small "Choose your language" window asks. You only see it once.
- **The welcome project is translated too**, and rebuilds itself in the new language if you switch before changing anything. The spelling dictionary follows the language (French and Spanish dictionaries are included); English keeps your US or UK choice.
- **Add or fix a language without programming.** A language is one small JSON file. **Export template…** gives you an empty one with a note beside every text saying what it is for; **Export this language…** gives you an existing language to correct; **Import…** tries it straight away. Read the guide: https://github.com/davidroberthoare/portmanteau/blob/master/docs/localization.md and the wiki page https://github.com/davidroberthoare/portmanteau/wiki/Languages-and-Translating . Please send finished translations back as a pull request or an issue.
- **Help.** The wiki has pages on every main view, compiling, styles and themes: https://github.com/davidroberthoare/portmanteau/wiki (Help › Help and guides opens it).
- The About window now has links to support the project or join in on GitHub. The "?" button above Settings is gone, since About and Help are in the Help menu.
- Known limits: the bundled fonts cover Latin scripts only (no Chinese, Arabic or Cyrillic yet), and a few technical messages are still English-only.

## v0.3.1

- Fixed: the browser version of 0.3.0 did not build, so the web page was not updated. This release brings the web version up to date with the themes.
- The Help menu no longer has the "Releases and source code" item, which did nothing useful. Check for Updates is still there.

## v0.3.0

- **Themes for the whole app.** Settings now has an **Appearance** tab. Pick a look from the dropdown: Light, Dark, Colourful, Monochrome, Cobalt, Solarized Light, Solarized Dark, Nord, Dracula, One Dark or Monokai. The change applies everywhere at once and is remembered.
- **Make your own.** Press Duplicate to copy any theme, then recolour it. Every colour has a plain-words description of where it is used, and a live preview beside the list shows the result as you go. The Global sliders (hue, saturation, lightness) shift all the colours together.
- **Share themes as files.** Export saves a theme as a small `.json` file; Import adds one someone sent you. Your themes live in a `themes` folder beside the app's settings, so you can also drop files in by hand.
- **Colours in the writing itself.** Themes can colour chapter headings, scene headings, character names, links, spelling underlines and find matches, and set the page and page-text colours (a dark theme gets a dark page).
- The interface now uses a smaller, more consistent set of colours throughout. Compile and exports, and the printed-page previews, are not affected: they keep their own styles and a white page.

## v0.2.2

- **Nothing is saved over your project unless you say so.** A project's folder is now written only by Save (Ctrl+S), or by Save in the question described below. The old behaviour of saving over it every few seconds is gone, so changes you decide you don't want never reach the file.
- **Quitting asks.** Closing the window (or File › Quit) with unsaved changes asks: Save, Don't save, or Cancel. A project that was never saved gets Save… (to choose where it lives). With nothing unsaved, quitting is instant.
- **Safety copy, like a word processor's autorecover.** While a project has unsaved changes, Portmanteau keeps a copy of it, refreshed every two minutes, off to the side (never in your project's folder). If the app stops unexpectedly, the next start offers to bring the changes back, still unsaved. Saving, or choosing Don't save, removes the copy. The copy is also kept if you open another project or install an update with unsaved changes.
- Fixed: project checkpoints were getting larger and larger (each one held a copy of all the earlier ones). They are now just the project.

## v0.2.1

- **Writing statistics.** A new Writing statistics window (inspector, View menu, or click the progress meter) shows time spent typing and reading, words added, edited and deleted, by day, week, hour of day and document, plus how your prose reads (sentence length, reading ease, dialogue share, repeated words).
- **Goals and encouragement.** Set daily and weekly goals for words or minutes of typing. The top-bar meter follows them, and there are streaks, badges and kind messages (all optional).
- Each document's word target now shows progress ("328 / 2500" with a bar).
- A **Compile** button in the top bar compiles again with the last settings; the notice that follows names the file, and clicking it opens it.
- The top-bar search field is gone. Ctrl+F's find bar has a **Search whole project** link that carries your search to the full Search page.
- Paragraphs now have a little space after them by default, and the sample projects no longer use blank lines between paragraphs.
- Pictures: a small anchor marks where each is tied to the text, they can be removed from the right-click window or the Document tab, and the right-click window can be moved.
- A friendly "create the first chapter" prompt in an empty binder.
- The Compile "Font" setting is now the Global font on the Styles tab.
- The status bar says the word total is for the whole project.

## v0.2.0

- **Pictures in your writing.** Insert an image (or drop or paste one in) and
  choose its size, put it left, centre or right, and have the text wrap around it
  with space around it, like in Word. Add a caption and a description. Right-click
  a picture for its settings in a window you can move, or use the list in the
  Document tab. Pictures and captions come out in PDF, Word, EPUB and HTML.
- **Text wraps around pictures in the editor**, not only in the exports.
- **Compile:** an optional cover page in PDF; contents page options (heading
  text, page numbers, dots between title and number); a Global font setting on the
  Styles tab that styles follow unless you give them their own.
- Book layout: trim sizes, inside and outside margins, headers and footers with
  page numbers and chapter names, and chapters starting on right-hand pages.
- **Removed:** the RTF export (Word, PDF, EPUB and the rest remain).
- Fixed: inserting a picture no longer adds a second, duplicate caption.

## v0.1.2

- **Portmanteau now runs in your web browser**, at
  https://davidroberthoare.github.io/portmanteau/ : the whole app, with your
  project saved in the browser, PDF/EPUB/Word and other exports that download,
  and File › Export / Open project as zip to back up or move a project (zips
  made by the desktop app open there, and the other way round).
- In the browser, pictures, research attachments and importing other files are
  not available yet.

## v0.1.1

- Spell-check no longer flags words like "I'm", "I'll" and names that the
  dictionary knows, and suggestions now come from the same dictionary.
- Linux builds now run on older distributions.

## v0.1.0

First public build of Portmanteau: a native, offline writing studio for novels,
screenplays, television and stage plays.

- Binder, corkboard and outline; prose and script editors with styles.
- Research notes, a story database, find and replace, spell-check.
- Snapshots and version comparison.
- Import from Fountain, Final Draft, Word and plain text.
- Export to PDF, EPUB, DOCX, RTF, Final Draft, Fountain, HTML, Markdown and text.
- A command-line tool and an MCP server for the same commands.
