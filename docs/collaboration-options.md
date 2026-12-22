# Collaboration: the options

Written 2026-12-21. Status (2026-12-22): **all five steps below are built**, plus Word comments (not tracked changes).
See `beta-review-plan.md` for the first step and `tauri/notes.md` for the rest.
Owner decisions (2026-12-21): one owner with the final say; Word comments are secondary; with shared
edits one can send just the text or the whole project. Simultaneous
editing is out of scope by the owner's choice. Sizes and server figures are estimates.

## The short version

The four scenarios are one feature with different delivery methods. All of them need the
same three things:

1. a **review copy** that remembers the version it started from;
2. a **merge** that compares three versions (the starting one, yours, theirs);
3. a **review screen** where the author accepts or rejects each change and comment.

Sending a file (1 and 2) needs nothing else. A server (3 and 4) only replaces the email
attachment. So: build the file version first, and add a small encrypted relay later.

| | 1. Comments by file | 2. Edits by file | 3. Web link | 4. Synced desktops |
|---|---|---|---|---|
| Feasibility | High | High; the merge is the hard part | Good, after 1 and 2 | Good, after 1 and 2 |
| Size of work | Small to medium | Large | Medium, plus running a server | Medium, plus the same server |
| Server | None | None | Small relay | Same relay |
| Privacy | Best: you choose who gets the file | Same | Good if encrypted; anyone with the link gets in | Good if encrypted |
| Main risk | Sending more than you meant to | Confusing conflicts | Leaked links; abuse of a public server | Two copies drifting apart |

## What others do

- **Scrivener** has the closest thing to scenario 2, "Import and Merge": people work on separate
  copies and the master's owner merges them. Forum posts say it lists documents that conflict
  and leaves a person to resolve them. Users report that Windows lacks it, and some find the
  routine painful. Staff suggest dividing work by chapter.
  ([thread](https://forum.literatureandlatte.com/t/collaboration/94971),
  [thread](https://forum.literatureandlatte.com/t/working-remotely-with-a-friend-on-the-same-project/127593))
- **Microsoft Word** "Combine" merges reviewers' marked-up copies, two at a time.
  ([Microsoft](https://support.microsoft.com/en-us/word/combine-document-revisions))
- **Dabble** gives beta readers a separate review copy through an invite link. They need a free
  account, can only comment, and on private copies do not see each other's comments. The author
  closes the round and the notes move into the book.
  ([guide](https://www.dabblewriter.com/docs/collaboration-sharing/beta-reader-guide))
- **Ellipsus** uses drafts: copy, edit, compare side by side, merge. Merging overwrites the main
  document with the draft, which is weak if both changed.
  ([help](https://help.ellipsus.com/support/solutions/articles/205000067239-compare-and-merge-drafts))
- **Final Draft** has live online sessions, plus tracked changes in a file you send.
  ([Final Draft](https://www.finaldraft.com/blog/tech-tips-track-changes-vs.-revision-mode))
- **Upwelling**, a research editor from Ink & Switch, is the best study of the problem. Writers
  wanted private drafts and a clear view of what changed. The team found that automatic merging
  can garble text, and that contradictions in meaning cannot be detected, so they favoured easy
  human review over clever merging. ([paper](https://inkandswitch.com/upwelling/))
- **Excalidraw** encrypts in the browser and puts the key after the `#` in the link, a part
  browsers do not send to the server. This suits scenario 3.
  ([explanation](https://plus.excalidraw.com/blog/end-to-end-encryption))

Not established: how Fade In handles this, or how WriterDuet settles offline conflicts.

**Lessons to take:** use rounds of review, not a permanently shared project; keep the author in
charge; show conflicts instead of guessing; avoid most conflicts by saying who has which chapter.

## What Portmanteau already has

Useful now:

- Every document and database item has a permanent id, so two copies can be matched even after
  renames and moves.
- Paragraph comparison, and undoing one change at a time (`revision.rs`).
- Comparison of a whole project with a checkpoint (`checkpoint.diff`).
- Project zips, which the web version can also open. A friend needs no installation.

Missing:

- **Comments are bare text.** They have no author, date, id, reply or "resolved" state.
- **The comparison looks only at text.** A change that is only a comment or only formatting
  does not show up.
- **It compares two versions, not three.** It cannot tell "you added this" from "they deleted it".
- **The starting version is not protected.** Only 30 checkpoints are kept, so it could be dropped.
- **The zip contains everything:** snapshots, checkpoints, research, private notes, and activity
  records. Someone you send a zip to today can read your deleted scenes.
- **Word files** do not carry comments or tracked changes in either direction.

## The options

### 1. Send for comments, merge them back

*Share for review* asks who it is for, which documents, and whether they may comment or edit.
It writes a review copy without history, notes or research unless you tick them. The reader opens
it on the desktop or the web, comments, and sends it back. Opening the returned file shows the
comments by person, to keep or dismiss.

- **Feasibility:** high. Comments do not change the text, so real conflicts are rare. If you
  rewrote the commented passage, the comment is shown beside its original wording, never lost.
- **Server:** none.
- **Privacy:** excellent, though the file is as private as the email that carries it. An optional
  password would help.

### 2. The same, with edits

For each piece of the project, the merge compares the starting version, yours and theirs:

- only they changed it: offer it as a suggestion;
- only you changed it: keep yours;
- both changed it: a conflict. Show both and let the author choose or edit.

Text is best handled by paragraph, with changed words highlighted. Titles, order, synopsis, status
and database items are handled one field at a time. One of you deleting a chapter the other edited
is always a question. A checkpoint is taken before any merge, so it can be undone.

- **Feasibility:** high, but this is the largest and most important piece. Start with text, titles,
  synopsis and new documents. Then binder order and deletions, then database items. Leave styles
  and export settings with the owner of the project.
- **Server:** none.
- **Privacy:** as for 1. The names on changes are typed in, not proven.

### 3. A link to the web version

The app encrypts a review copy, uploads it and gives you a link. The friend's browser downloads,
decrypts and opens it in the existing web version. *Send back* uploads their changes. Your app
checks for replies and opens the review screen from 1 and 2.

- **Feasibility:** good. The web app exists; sharing, the relay and a simplified reviewer view
  do not. "Faster" is true for starting, since nothing is installed.
- **Server:** low (see below).
- **Privacy:** the server holds scrambled data only. **Anyone who has the link can open it**, so
  links need an expiry date, a *Stop sharing* button and an optional password sent separately.
  Stopping cannot recall what someone already downloaded.
- **Limit:** whoever serves the web page could, if hacked, serve a page that steals the key. Keeping
  the web app and the relay on different hosts reduces that risk; it does not remove it.

### 4. Both on desktops, through a relay

Each person keeps a full copy. *Send my changes* uploads an encrypted package; the other app says
"Sam sent changes to 3 chapters" and opens the review screen.

- **Feasibility:** good once 2 is solid. The new difficulty is that both copies must agree on
  the last shared version after every exchange, including rejected changes, or old suggestions
  keep coming back.
- **Simplest rule:** one person owns the project and the merged version. Co-authors send changes to
  the owner and receive the result. Equal partners could come later.
- **"Someone is editing":** easy as a notice ("Sam is working on Chapter 4, 10 minutes ago"). It
  should advise, not lock, because a lock fails when someone is offline or forgets.
- **Privacy:** the same encryption. Removing a co-author means a new key for future changes; they
  keep what they already have.

## The server

A relay should be a mailbox that cannot read its mail. It stores encrypted packages, lists new ones
and deletes expired ones. Merging happens in the app.

- **Load:** very light. A novel's text is usually under 1 MB before compression, but pictures and
  research files can be many times that, so they should be optional and capped. A thousand open apps
  checking once a minute is about 17 tiny requests a second. A small rented server is ample.
- **Complexity:** one small program, a small database and a folder. Polling is enough; live
  connections are unnecessary.
- **It still sees** internet addresses, times and sizes, though not titles or text.
- **Lost keys** cannot be recovered by anyone. Your local copy is always the real one.

**Private or public?** The program is the same; the responsibility is not. A public one makes you the
host of strangers' files, which you cannot inspect: abuse reports, storage limits, takedown requests,
privacy law, backups and uptime. Start with one you run for people you know, let others run their own,
and decide about a public one after real use.

## Two approaches not recommended

- **Git underneath** (an earlier idea in `roadmap.md`). It merges lines of files, not
  paragraphs and chapters, so conflicts would surface as broken project files. It also needs hosting
  accounts. Borrow its ideas, not the tool.
- **Automatic-merge technology** (CRDTs, such as Automerge and Yjs). It is built mainly for live
  editing. It combines everything without asking, while you want to review, and it would change how
  every document is stored.

## Suggested order

1. **Better comments:** author, date, replies, resolved.
2. **Review copies and returning comments** (scenario 1), leaving private material out by default.
3. **Merge and review of edits** (scenario 2). Test this with a real co-author before any server.
4. **Private relay and web link** (scenario 3).
5. **Desktop exchange and "working on" notices** (scenario 4).

**Word comments and tracked changes** deserve a place too, possibly after step 2, because many
professional editors will work only in Word. They could feed the same review screen.

Steps 1 to 3 keep the app offline. Steps 4 and 5 would need a new exception to the no-network rule in
`AGENTS.md`: off by default, used only for projects the writer chooses to share.

## First version: a beta-reader round (proposed)

**What happens**

1. The author chooses *Share for review*, picks the chapters and names the reader. Each reader gets
   their own file, so readers do not see each other's comments.
2. The reader opens it in the web version or on the desktop. They see a plain reading view: they can
   select text and comment, but not change the text.
3. The reader chooses *Send comments back*, which saves a small file holding only their comments.
4. The author opens that file. The comments appear in the chapters under the reader's name, to
   reply to, resolve or dismiss. Opening a newer file from the same reader adds only what is new.

**What it needs, in building order**

1. **Real comments.** Each gets an id, author, date, replies and a resolved state, kept in a list on
   the document, with the text pointing to the id. A passage must be able to carry several comments:
   today it can hold only one, and two readers will pick the same sentence.
2. **Review copy.** New files built from only the chosen chapters. History, notes, synopses, research,
   the story database and activity are left out. A test must prove that none of it is in the file.
3. **Reading view** for review copies.
4. **Returned comments.** Each carries its quoted text and position. If the passage has since
   changed, the comment is listed under "passage changed" with the original quote, never dropped.

Each step is usable on its own. None uses the network. The author's text is never changed by a
returned file.

**Left for later:** edits by reviewers, passwords on files, the web link, Word comments.

## Decisions for the owner

1. ~~Who comes first?~~ Beta readers who comment (owner, 2026-12-21).
2. ~~One owner or equals?~~ One owner (2026-12-21).
3. ~~Word files?~~ Welcome, but secondary (2026-12-21).
4. Would you want to be responsible for a public server, or only a private one?
