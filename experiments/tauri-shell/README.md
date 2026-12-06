# Tauri shell spike

A throwaway experiment: Portmanteau's existing command API behind a Tauri 2
window, with a TipTap editor. Nothing outside this folder was changed. Spec:
`docs/experiments/tauri-spike.md`.

## What it does

- Left: the document list (`document.list`). Middle: a TipTap editor on a
  soft-white 650 px page. Top: title, word count, Save.
- Clicking a prose document calls `document.get` and maps `RichDocument` to
  TipTap JSON (bold, italic, underline, strikethrough, hard breaks). Pictures
  show as grey chips (notes: see round two).
- Save sends the editor's plain text to `document.update`. **Styles are lost on
  save** (known, by design here). The project lives only in memory
  (`Workspace::demo()`), nothing is written to disk.
- Ctrl+B / I / U and three toolbar buttons.
- **Round two (static demonstration, not interactive):** every paragraph now
  carries its `style_id`, and the look comes from one CSS rule per style id
  (the "stylesheet"). Real script documents (Cold Harbor, The Lamp Room) open
  with their own element styles instead of the old message. A new first entry,
  **★ Styles lab (demo)**, shows what the page can do; see below.

## Run it

Needs Node.js with npm and the Tauri Linux libraries (see the spec).

```sh
cd experiments/tauri-shell
npm install
npm run tauri dev                                  # live editing
# or the built binary:
./src-tauri/target/debug/portmanteau-tauri-shell
```

Build only (what was verified):

```sh
npm run tauri build -- --debug --no-bundle
```

## Styles lab: what it shows

The page is 612 pt wide, so point values in a style mean what they mean in the
exporter; scripts get a 108 pt left margin against 72 pt on the right.

| Feature | How it is done | Status |
| --- | --- | --- |
| Custom paragraph styles (body, epigraph, block quote, boxed) | attribute `styleId` plus one CSS rule per id | built |
| First-line indent, left and right margins | `text-indent`, `margin-left`, `margin-right` per style | built |
| Screenplay elements (scene heading, action, character, dialogue, parenthetical, transition) | same mechanism, mono font, indents in points | built; indents are the usual film values, not read from the project |
| Drop cap | `::first-letter` on a style | built |
| Paragraph and inline borders | CSS border; inline one is a mark | built |
| Highlights in two colours | a mark with a colour | built |
| Footnotes | inline node holding its text; number from a CSS counter | built; display only |
| Parallel text | `parallel` node with two `column` nodes | built; no way to insert one yet |
| Spelling (red wave) and grammar (blue double) marks | ProseMirror decorations over a fake word list and patterns | built; display only, no menu or fixes |

Not built: editing a style and watching the document follow, Enter moving to
the next style, a popup on a flagged word, real pagination.

**Not seen on screen.** This round was only type-checked and built
(`npm run build`). I was not allowed to start a preview server, so the lab has
not been looked at in any browser. Expect to fix small visual things.

## Findings

Measured on this machine (Node 18.19, Rust 1.95, WebKitGTK 2.52):

- **Cold build:** about 9 min wall clock (38 min CPU) for a debug build,
  including all of Tauri/wry/GTK and our API crates. Incremental builds are
  much shorter. Not measured.
- **Size:** debug binary 413 MB; `src-tauri/target` 3.6 GB; `node_modules`
  100 MB. A release build would be far smaller; not built.
- **Build result:** succeeded with no Rust warnings and a clean `tsc`.
- **Not measured:** memory use, startup time, typing feel, spell-check,
  long-paste performance. The app was not launched (the spec leaves that to
  the owner), so **nothing was seen on screen**; the layout and styling are
  untested visually.

Where this approach is likely to hurt (reasoned, not tested):

- **One layout engine versus two.** The editor lays text out with CSS; PDF, EPUB
  and DOCX use the Rust layout. A drop cap, a border, parallel columns or a
  margin must be implemented in both, and they can disagree. egui's Paged view
  draws the exporter's own pages, so it cannot disagree. A browser editor would
  need a Paged preview built the same way.
- **Pagination.** CSS has no pages in an editable flow. The page above is one
  long sheet; page numbers, widow control and "page 3 of 212" come from the Rust
  side.
- **Native spell-check.** Off here on purpose (`spellcheck="false"`); WebKitGTK
  only underlines if enchant and a dictionary are installed. The existing
  Hunspell and Harper code would have to feed decorations, as the lab fakes.
- **Undo.** TipTap keeps its own history; it would have to be reconciled with
  `src/history.rs` and the command layer's snapshots.
- **Paste.** HTML pasted from Word or the web arrives as markup and must be
  filtered to the style set. Not tried.
- **Parallel text, notes, comments** fit as nodes, but each needs a matching
  `RichDocument` shape and a command; the model has none for columns today.
- **Cursor and range commands** (`CaretRequest`, search select, `@` mentions)
  would be rebuilt on ProseMirror positions.

## Analysis: how close can the screen be to the PDF?

Based on reading `crates/portmanteau-export/src/pdf.rs`; nothing here was
measured.

**The PDF engine is simple and predictable.** It takes each character's width
from the font file (skrifa), with no kerning. It breaks lines greedily (fill
until the next word does not fit), does not hyphenate, and justifies by
stretching spaces. A style is a handful of numbers (`ElementStyle`: font, size,
leading, left, right and first-line indent, before, after, align, bold, italic,
uppercase).

**A browser does nearly the same by default.** It also breaks lines greedily
and justifies by stretching spaces. With the same bundled Liberation fonts, the
same point sizes, the same page width and kerning off (`font-kerning: none;
font-variant-ligatures: none`), the two should break lines in nearly the same
places. Not pixel-identical (sub-pixel rounding, punctuation break rules), but
the same paragraph shape.

**Where they differ by nature:**

- Page breaks exist only in the PDF. That is already true of the egui editor;
  the answer is the same, a Paged view drawn from the real export.
- Screenplay page rules (no stranded character cue, (MORE)/(CONT'D)) belong
  to the PDF, correctly.
- The lab's new features exist only on screen. Each needs a model field plus
  PDF drawing code:

| Feature | PDF work |
| --- | --- |
| Highlight, inline border | Small: a rectangle behind a run of text |
| Paragraph border | Small to medium: a box, split across a page break |
| Drop cap | Medium. The exporter already narrows lines beside a wrapped picture, and a drop cap is the same trick |
| Parallel columns | Largest: two flows side by side that break pages together |

HTML and EPUB get these almost free (they are CSS already). Word has native drop
caps, borders and highlights, and a table for columns.

**One engine for both (the browser prints the PDF)?** Not advised. The PDF would
vary by operating system (each uses a different web engine), and the screenplay
page rules and exact layout control would be lost. Keep the Rust exporter as the
reference; the screen follows it.

## Analysis: two sources of truth

Three separate things:

1. **Style values** (indents, sizes): can be one source. `web.rs` already turns
   the project's styles into CSS for HTML and EPUB; the editor would load that
   same CSS, so a style is defined once. This spike hard-codes the values,
   which is where the duplication came from.
2. **How a feature is drawn** (CSS on screen, Rust in the PDF): genuinely two
   pieces of work per feature, but not new. The egui editor already draws text
   its own way, apart from the PDF layout. A browser replaces that engine; it
   does not add one. A cheap automated check could compare line breaks on screen
   and in the PDF and flag drift.
3. **The text itself**: the Rust project stays the only owner. The editor holds
   a working copy of the open document and sends it back after a pause in
   typing, as egui does now. Needed:
   - a converter each way (one direction is in this spike; the other is about
     the same size);
   - one command that accepts styled content, so saving keeps styles;
   - a translation between "paragraph 12, character 40" and editor positions,
     for search results, grammar issues and caret requests;
   - a "document changed" signal, so the editor reloads when something else
     edits the open document (search and replace, an MCP agent).

   Rule: the editor allows exactly what the model can hold, so nothing is lost
   on save.

Verdict: moderate setup (a few days to wire properly), then routine. The
ongoing cost is the per-feature pair in point 2, which egui already pays.

Notes and awkward bits:

- Node 18 is too old for current Vite, so Vite is pinned to 5. Tauri CLI 2 ran
  fine on it.
- The Rust-to-JS boundary is painless: `ApiResponse` already derives
  `Serialize`, so the one `execute` command is about ten lines.
- The model maps onto TipTap cleanly for marks. Not covered: links and picture
  content (chips only). Paragraph styles and notes are covered in round two.
- Saving flattens to text through `document.update`, so a real version would
  need a command that accepts rich content.
- The icon is `assets/icon/icon.png`; Tauri requires one.
- Fonts are copied from `assets/` into `public/fonts/` for `@font-face`.

## To try by hand

Typing feel, selection, copy/paste, undo/redo, Ctrl+B/I/U; whether spell-check
underlines appear (WebKitGTK may need them switched on); pasting a long chapter
several times; window resizing, font rendering and startup time against the
egui app.
