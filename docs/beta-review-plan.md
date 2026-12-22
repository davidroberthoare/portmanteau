# Beta-reader review: build plan

Branch: `beta-reader-review`, cut from `master` at `6b2f2f2`. Written 2026-12-21 from reading the code.
Background and reasons: `collaboration-options.md`. **Built on 2026-12-21. The wiki page became `Sharing-with-Others.md`.**

**Goal:** the author sends chosen chapters to a beta reader as a file; the reader comments on them in
the web version or on the desktop; the author opens the returned file and sees the comments in place.

## How to use this plan

- Read `AGENTS.md` first. Its rules win over this file.
- Do the steps in order. Each ends with a working app, passing checks and **one commit on this branch**.
  Tick the box here in the same commit. Do not push or merge; the owner decides that.
- The design decisions are settled. If one turns out to be impossible, stop and tell the owner.
- Line numbers were right at `6b2f2f2` and will drift. Search for the names.
- Leave `tauri/src-tauri/update-public-key.pub` alone. It was untracked before this work and is not part of it.

| Step | Result | Done |
|---|---|---|
| 0 | Comments on plain text survive a save | [x] |
| 1 | Real comments in the core: id, author, date, replies, resolved, several per passage | [x] |
| 2 | The editor and comments panel use them | [x] |
| 3 | *Share for review* writes a safe review copy | [x] |
| 4 | Opening a review copy gives a read-and-comment view | [x] |
| 5 | The reader sends comments back and the author opens them | [x] |
| 6 | Documentation and a full check | [x] |

**Not in scope:** reviewers editing text, passwords, any network use, links, Word comments, live editing.

## Settled design

**Comments are records on the document; the text only points to them.**

```rust
// crates/portmanteau-core/src/comments.rs (new; re-export from lib.rs)
pub struct Comment {
    pub id: String,              // new_id("cmt")
    pub author: String,          // "" = the owner of this project, shown as "You"
    pub created: String,         // now_stamp()
    pub text: String,            // plain text
    pub quote: String,           // the passage as it was when the comment was made
    pub resolved: bool,
    pub replies: Vec<Reply>,     // Reply { id, author, created, text }
    pub review_id: Option<String>, // set when it came from a reader
}
```

- `Document` gains `comments: Vec<Comment>`.
- `TextRun.comment: Option<String>` is **replaced** by `comments: Vec<String>` (comment ids, sorted,
  no duplicates). One passage can carry several.
- No migration: old comments are dropped. The owner has been told, and `AGENTS.md` forbids shims.
- A comment whose id is on no text is **detached**. It is kept and listed with its `quote`. This happens
  when the passage is deleted, and undo attaches it again.
- **Positions** are `start`/`end` in characters over the whole document, exactly as `search.find` counts
  them: `RichDocument::editor_text()`, paragraphs joined by one `\n`. The front end already converts with
  `docCharToPmPos` and `pmPosToDocChar` in `tauri/src/editor/positions.ts`. Never count any other way.

**A review copy is an ordinary project zip** with `Project.review` set, so both apps can already open it.

```rust
pub struct ReviewInfo   { pub id: String, pub project_id: String, pub reader: String, pub message: String, pub created: String }
pub struct ReviewRecord { pub id: String, pub reader: String, pub created: String, pub documents: Vec<String>, pub dismissed: Vec<String> }
```

- `Project.review: Option<ReviewInfo>`: only in a review copy.
- `Project.reviews: Vec<ReviewRecord>`: only in the author's project; which copies were sent.
- Use `#[serde(default)]` on all new fields, as neighbouring fields do.
- **A review copy has a new `Project.id`.** The browser stores projects by id, so reusing the author's
  would let a review copy overwrite the original in the same browser. The original id is in `review.project_id`.
- Document ids are kept. They are how comments find their way home.

---

## Step 0. Fix: comments on plain text are lost on save

**This is a real bug today**, confirmed with the CLI: a comment on unformatted text disappears after save
and reopen, while one on bold text survives.

Cause: `crates/portmanteau-api/src/compact.rs`. `inline()` and `paragraph()` write a run as a bare string
when `run.marks.is_empty() && run.link.is_none()`, without looking at `run.comment`.

1. Add `TextRun::is_plain()` in `crates/portmanteau-core/src/rich_text.rs` (no marks, link or comment) and
   use it in both places.
2. Tests in `compact.rs`: a commented plain run round-trips, both as a paragraph's only run and between
   other runs. Check that the tests fail without the fix.

Commit: `Keep comments on plain text when a project is saved`.

## Step 1. Real comments in the core

**Files:** `portmanteau-core/src/{comments.rs, rich_text.rs, model.rs, lib.rs}`,
`portmanteau-api/src/lib.rs`, `portmanteau-mcp/src/lib.rs`, `AGENTS.md` §7, generated types.

1. Add the types above. Give them the same `ts_rs` attribute and derives as `Snapshot`.
2. Update every use of `TextRun.comment` (`grep -rn "comment" crates/portmanteau-core/src/rich_text.rs`):
   the struct, constructors, `split_content`, `append_text`, and `is_plain` from step 0.
3. In `rich_text.rs` replace `comments()` with these methods on `RichDocument`:
   - `mark_comment(start, end, id) -> bool`: puts the id on all text in the range, across paragraphs if
     needed. Split runs with the existing private `split_content`. False if the range holds no text.
   - `unmark_comment(id)`: removes the id everywhere.
   - `comment_ranges() -> Vec<(String, usize, usize)>`: first start and last end of each id.
   - `keep_comments(&dyn Fn(&str) -> bool)`: removes ids that fail the test, **including inside footnotes**.
   - After changes, join neighbouring runs with identical formatting. `convert.ts` relies on this.
4. Commands. Replace the `comment.list` arm and add the rest:

| Command | Payload | Behaviour |
|---|---|---|
| `comment.list` | `{id}` | Array in reading order, detached last: all `Comment` fields plus `start`, `end` (null when detached), `attached` and `passage` (the text now) |
| `comment.add` | `{id, start, end, text}` | Creates the record, fills `quote`, marks the text, returns the comment. Refuse blank text or a range with no text |
| `comment.update` | `{id, comment, text?, resolved?}` | Changes only what is given |
| `comment.reply` | `{id, comment, text}` | Adds a reply |
| `comment.delete` | `{id, comment}` | Unmarks and removes. With a `review_id`, also adds the id to that review's `dismissed` (used in step 5) |

   In each, `id` is the document. Every change calls `doc.touch()` and `self.touch()`. Limit a comment or
   reply to 20,000 characters.
5. Keep records with their text elsewhere in the same file:
   - `document.update` with `content`: after setting it, call `keep_comments` so ids with no record go.
   - `document.split`: a comment whose id is only in the moved paragraphs moves to the new document. One
     that spans the cut stays in the first, and its id is removed from the second.
   - `document.merge`: append the second document's comments to the first.
   - Snapshots hold only `content`. Restoring one (`snapshot.restore`, `snapshot.revert`) can bring back ids
     of deleted comments, so call `keep_comments` there too.
6. Add catalogue entries, MCP tools (`add_comment`, `update_comment`, `reply_to_comment`, `delete_comment`;
   `list_comments` exists) in both the definitions and the mapping, and the `AGENTS.md` table and tool list.
7. Add `open_comments: u32` (unresolved) to `DocumentRow`, filled in `document.list`.
8. Regenerate types: `UPDATE_TS_BINDINGS=1 cargo test -p portmanteau-api --features ts --test ts_bindings`.
9. Note the changed fields in `docs/notes.md`.

**Tests** (`Workspace::demo()`): two overlapping comments on one passage; a comment across two paragraphs;
accented letters and emoji before the range; delete the passage and the comment is detached; split, merge and
snapshot restore; save and reopen; `plain_text()`, word count and an exported TXT contain no comment text.
Update the existing test `comments_ride_on_the_text_and_are_listed`.

The front end does not compile between steps 1 and 2. **Commit steps 1 and 2 together**, because the app must
run at every commit: `Give comments an author, date, replies and a resolved state`.

## Step 2. The editor and the comments panel

**Files:** `tauri/src/editor/{schema.ts, convert.ts, CommentsPanel.tsx, ProseEditor.tsx, Toolbar.tsx,
editor.module.css}`, `tauri/src/api/index.ts`, `tauri/src/shell/Binder.tsx`, `tauri/e2e/round4.mjs`.

1. `schema.ts`: the `Comment` mark's attribute becomes `id` (`data-comment-id`). Keep `inclusive: false` and
   `excludes: ""`. The empty `excludes` is what allows several comment marks on the same text.
2. `convert.ts`: one mark per id, and back to a **sorted** `comments` array, left out when empty. Update
   `sameFormat`. Add tests to `convert.test.ts` and `schema.test.ts`, including two ids on one run.
3. Typed wrappers in `api/index.ts`: `commentList`, `commentAdd`, `commentUpdate`, `commentReply`, `commentDelete`.
4. **Adding a comment.** Today an empty comment is created and typed into. Instead:
   - *Comment* opens the panel with a draft box for the selection, or for the word at the caret, as
     `addComment` does now. Nothing is stored yet.
   - Keep the draft's `from`/`to` in state and map them through `transaction.mapping` on every editor
     transaction, so typing elsewhere does not move the target.
   - *Save*: `await autosave.flush()`, call `commentAdd` with positions from `pmPosToDocChar`, then add the mark.
5. **Changing marks.** Use `editor.state.tr` directly with `addMark`, and `removeMark` given the **mark
   instance**; passing the mark type would remove everyone's comments there. Do not use Tiptap's `setMark`.
   Set `addToHistory` to `false`, so undo never restores a mark whose record is gone.
6. **Pasting.** Add `transformPasted` to drop comment marks whose id does not belong to this document.
7. **Panel.** Load with `commentList`; reload after own changes and on `onProjectChanged`. Each entry shows
   the author (`tr("You")` when empty), date, passage, text, replies, and *Reply*, *Resolve*/*Reopen*, *Edit*
   (own comments only) and *Delete* (confirm first). Resolved ones hide behind a *Show resolved* switch and
   lose their highlight. Detached ones go under *Passage changed*, with the original quote.
8. Render all comment text as plain text. Never use `dangerouslySetInnerHTML`: from step 5 on it comes from
   other people.
9. The toolbar badge and a small binder badge show unresolved counts (`open_comments`).
10. Double-clicking commented text opens the panel at that comment, as now.
11. Update the first half of `e2e/round4.mjs`. It uses the old textarea and `comment.list` shape.

**Done when:** in the debug app you can add two comments on the same word, reply, resolve, save, reopen and
see them. The checks below pass and the `write` shot looks right.

## Step 3. Create a review copy

**Files:** new `crates/portmanteau-api/src/review.rs`; `lib.rs`; `portmanteau-core/src/model.rs`;
`crates/portmanteau-web/src/lib.rs`; new `tauri/src/shell/ShareDialog.tsx`; `FileMenu.tsx`, `Shell.tsx`.

1. `review_copy(project, documents, reader, message) -> Project`. **Start from `Project::new` and copy in only
   what is listed here. Never clone the project and delete things**, or a field added later will leak.
   - Copy: title, subtitle, author, kind, `styles`, `style_sheets`; set `review`.
   - For each chosen document: id, parent, order, title, kind, medium, `style_sheet_id`, `show_title`, `content`.
     Everything else keeps `Document::new` defaults with **empty** synopsis and notes.
   - Include the folders above a chosen document, with only id, parent, order, title and kind. Replace the
     folders `Project::new` makes with the author's own, so there are never two called "Draft".
   - Clean `content`, including inside footnotes: remove all comment ids; remove `item:` links; remove
     `note:` links to documents that are not included. Keep the text and web links.
   - Refuse research documents, an empty selection and a blank reader name.
2. Pictures: include only files in `assets/` that the copied content uses. Get bytes the way
   `Workspace::zip_bytes` does (`read_assets` or `memory_assets`), then `archive::pack_zip`.
3. `Workspace::review_zip_bytes(...)` returns the bytes. The command `review.create`
   `{documents, reader, message?, path}` writes them (temporary file then rename, as `pack_zip` does), adds a
   `ReviewRecord` to `project.reviews`, and calls `touch`. Record it only if the file was written.
4. Browser: the core has no disk. In `portmanteau-web`, handle `review.create` beside `project.pack`, using
   the same `downloads` list.
5. `restore_checkpoint` must keep the current `reviews`, as it keeps `activity`.
6. Catalogue, MCP (`create_review_copy`), `AGENTS.md`, typed wrapper.
7. *File > Share for review…*: reader's name, optional message, and a chapter list with checkboxes (Draft,
   Front Matter, Back Matter; never Research). Tick Draft documents with `include_in_export` at first. State
   plainly: "Your notes, synopses, research, characters, history and comments are not included." Suggested
   name: `<title-slug>-for-<reader-slug>.portmanteau.zip`. Flush the editor's autosave first.

**The privacy test is the most important test in this plan.** Fill every private place with its own marker
word: synopsis, notes, label, status, existing comment and reply, snapshot, checkpoint, research, database
item, activity, ignored word, logline, contact, genre, labels, export settings (`export` and `formats`), cover,
an unselected chapter's title and text, and an unused picture's name. Unzip the copy and assert that **no file
name or content** contains any marker. Search the unpacked files, because zip data is compressed. Also
assert that the chosen text is there and the project id is different.

Commit: `Share chosen chapters as a review copy`.

## Step 4. The reader's view

**Files:** `portmanteau-api/src/lib.rs`, new `tauri/src/shell/ReviewShell.tsx`, `Shell.tsx`, `ProseEditor.tsx`.

1. **The core enforces read-only.** At the top of `Workspace::execute`, when `project.review` is set, refuse
   anything not on an allow-list, with a clear message. Allow: `project.info`, `project.new`, `project.open`,
   `project.open_zip`, `project.save`, `project.pack`, `document.list`, `document.get`, `comment.*`,
   `review.return`, `style.get`, `style.css`, `style.sheets`, `search.find`, `spell.language`, `stats`,
   `commands`. Test that `document.update` is refused and `comment.add` works.
2. Add `review` (null or the `ReviewInfo`) to `project_summary` and `ProjectInfo`.
3. In `Shell.tsx`, after all hooks, return `<ReviewShell>` when `info.review` is set. It has: the book's title,
   "Review copy for {reader}", the author's message, the list of chapters (hide empty folders), the text, the
   comments panel always open, *Save* on the desktop, *Send comments back* (step 5) and a way to open another
   project. No rail, inspector, compile or insert menus. Its shortcuts must not include new or compile.
4. `ProseEditor` gets `readOnly`: `editable: false`, `tabindex="0"`, no autosave, no `documentUpdate`, no
   `statsRecord`, and no title field, formatting toolbar, find-and-replace, mention or cue popups, checks,
   heading split or merge prompt. *Comment* stays.
5. **Test selecting text early**, on the desktop (WebKit) and in Chrome, with mouse and keyboard. If selection
   does not reach the editor with `editable: false`, use an editable editor with a ProseMirror
   `filterTransaction` that rejects document changes lacking a `comment` meta.
6. `Project::new` and loading always add the four fixed folders. That is expected in a review copy.

This stops accidental edits. It is not copy protection, and the interface must not claim it is.

Add `e2e/review-copy.mjs` (`review.mjs` already exists and is something else) and a shot of the reader's view.

Commit: `Open review copies in a read-and-comment view`.

## Step 5. Send comments back and open them

**Files:** `portmanteau-api/src/review.rs`, `portmanteau-core/src/comments.rs`, `lib.rs`,
`portmanteau-web/src/lib.rs`, `tauri/src/web/client.ts`, `ReviewShell.tsx`, `FileMenu.tsx`, `Shell.tsx`.

1. **`review.return {path}`** (only in a review copy) writes one JSON file, suggested name
   `<title-slug>-comments-from-<reader-slug>.json`. It holds comments and short quotes, never whole chapters:

```json
{ "format": "portmanteau-comments", "version": 1, "review_id": "…", "project_id": "…", "reader": "Sam",
  "documents": [ { "id": "doc-…", "title": "…", "comments": [
    { "id": "cmt-…", "created": "…", "text": "…", "replies": [],
      "start": 120, "end": 134, "quote": "…", "before": "32 characters", "after": "32 characters" } ] } ] }
```

2. **`review.import {path}`** or `{data}` (base64, for the browser). **Treat the file as hostile:**
   - Refuse over 5 MB, a wrong `format` or `version`, or a `project_id` that is not this project ("These
     comments are for a different project"). Validate everything before changing anything.
   - Cap comments at 5,000 and each text at 20,000 characters. Reject ids that are not `cmt-` plus letters
     and digits. Never use anything in the file as a path.
   - Take the author's name from the matching `ReviewRecord`. If there is none, for example after restoring a
     backup, use the file's `reader` and add a record.
   - Save a checkpoint first, labelled "Before comments from {reader}", unless there is nothing new.
3. For each comment:
   - in `dismissed`: skip;
   - id already here with the same `review_id`: update the text and add unseen replies. Keep `resolved`, the
     author's own replies and its place;
   - id already here from anywhere else: skip and count it as a problem;
   - otherwise add it with `author` and `review_id`, and mark the text where `locate` says. If `locate` finds
     nothing, keep it detached;
   - document no longer exists: do not lose it. Return it under `missing`, with chapter title, quote and
     text, and show that list to the author.
4. **`locate(text, start, end, quote, before, after) -> Option<(start, end)>`** in `comments.rs`, on characters:
   1. If the quote is still at `start` with the same `before` and `after`, use it.
   2. Otherwise find every occurrence of the quote. Score each by how many characters match going outward
      from it into `before` and `after`. Take the best; on a tie, the nearest to `start`.
   3. Accept it if the score is at least 8, or if it is the only occurrence and the quote has at least 12
      characters. Otherwise return `None`. A detached comment is better than one on the wrong passage.
5. Answer with `{reader, added, updated, skipped, detached, missing, documents}`.
6. Browser: `review.return` goes through `downloads` as in step 3. In `client.ts`, add `review.import` to the
   branch that sends an upload's bytes as `data` for `document.import`.
7. Interface: *Send comments back* saves the file and says "Now email this file to {author}." If the project
   author is blank or the default "Your name", say "the author". *File > Open a reader's comments…* uses
   `pickFile`, flushes autosave, shows "{count} new comments from {reader}", and opens the first chapter that has
   one, with the panel open.
8. Catalogue, MCP (`return_review_comments`, `import_review_comments`), `AGENTS.md`, typed wrappers.

**Tests:** full round trip in Rust with two readers commenting on the same sentence; import the same file twice
(no duplicates); a second file with one new and one edited comment; a dismissed comment stays away; a
paragraph added above; the quote edited; a repeated short word; chapter deleted; wrong project; damaged and
oversized files leave the project unchanged. Extend `e2e/web.mjs`: open a review copy, comment, download the return file.

Commit: `Bring beta readers' comments back into the project`.

## Step 6. Documentation and a full check

1. New wiki draft `docs/wiki-draft/Beta-Readers.md`, linked from `_Sidebar.md` and `Home.md`. Update `Write-View.md`,
   `Web-Version.md` and `Keyboard-Shortcuts.md` where they mention comments or files. Do not publish the wiki.
2. `README.md`: add the feature and correct "No collaboration or sync" to say there is no live collaboration or sync.
3. `AGENTS.md`: §4 (comments), §6 (`Comment`, `review`, `reviews`), §11 (comments are no longer only private
   notes). Update `docs/roadmap.md`, `docs/tauri/notes.md` and the status in `collaboration-options.md`.
4. Run every check, then try the whole round once by hand: share, open in the browser build, comment, send
   back, open. Tell the owner in plain language what works and what was not checked.

---

## Every visible text

All interface text goes through `tr()`/`trf()`. In each step that adds text:

1. Single words need a note in `assets/languages/context.json`.
2. Run `UPDATE_LANGUAGE_TEMPLATE=1 cargo test the_template`, then `cargo test the_template` again.
3. Add French and Spanish to `assets/languages/fr.json` and `es.json`. Remove keys whose English changed or went:
   the panel's "Notes to yourself on the text…" line, for one.

## Checks for every step

Two cargo commands at once only wait for each other, and two e2e scripts clash on port 4444. The cargo and npm
groups can run side by side.

```sh
cd app && cargo build --workspace && cargo test --workspace
```

```sh
cd app/tauri && npm run typecheck && npm test
```

Then, one after the other:

```sh
cd app/tauri && npm run tauri build -- --debug --no-bundle
node e2e/round4.mjs
npm run shots
```

- Look at the PNGs in `app/shots/tauri/`.
- For steps 3 to 5 also build the browser version (`scripts/build-web.sh <dir>`) and run `node e2e/web.mjs <dir>`.
- Run the full `npm run e2e` (about ten minutes, in the background) before the commits for steps 2 and 5. It kills
  a running debug app, so check that the owner is not using one.
- Do not start a development server and leave it running.
- Format only files you changed. Never run `cargo fmt` on the whole repository.

## Easy mistakes

- Using bytes or JavaScript string length for positions. Use characters, through the existing helpers.
- Making the review copy by cloning the project.
- Reusing the author's project id in the review copy.
- Removing a comment mark by type instead of by instance.
- Forgetting footnotes: their text is a `RichDocument` inside the text.
- Treating `docs/architecture.md` as current. It describes the old interface.
- Adding features to the old interface in `src/`. It only has to keep building and passing its tests.
