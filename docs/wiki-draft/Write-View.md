# The Write view

This is where you spend most of your time: the binder on the left, the page in the middle, and details about the current document on the right.

![The Write view](images/view-write.png)

## The binder

Click a document to open it. Right-click for options such as taking a snapshot of that document. The number at the right of each row is its word count. Use **Insert > New chapter** (or the **+** at the top of the binder) to add a document: it appears inside whichever folder you have selected, or at the top of the Contents folder if nothing is. **Edit > Move document up / down** reorders.

**Drag and drop:** you can also drag a row. A line between two rows shows where it will land; a highlighted folder means it will go inside that folder (hold over a closed folder for a moment and it opens). A folder cannot be dropped inside itself. Right-click > Move up / Move down still works.

The **Collections** at the bottom open the Corkboard and your Research notes.

## The toolbar above the page

| Control | What it does |
|---|---|
| **Path** (Contents / Part One / Chapter…) | Shows where the current document sits in the binder |
| **− 100% +** | Zoom the writing page. It only changes how big the text is on screen, not your output |
| **Focus** | Hide the binder and inspector (also **F11**) |
| **Paged / Continuous** | *Continuous* is the normal editing view. *Paged* shows the document as real printed pages, exactly as they will compile (read-only: click a paragraph to jump back to Continuous and edit it) |
| **Paragraph style** (dropdown next to the path) | Shows the style of the paragraph where the cursor is and sets the style of the selected paragraphs. Works for prose and for scripts |
| **Spelling** | Opens the spelling strip. Misspelled words get a red underline; turn checking off in Settings. In the strip, the **‹ ›** arrows step through the misspelled words (each step goes to the word's first place in the text), the drop-down lists them all with how often each occurs, the suggestion buttons replace every occurrence, and **Ignore** and **Add to dictionary** deal with the word (Ignore lasts for this session; Add saves it). Names from your Database are never flagged |

## Writing prose

Type as you would in any word processor. The **H** button (or **Ctrl+Shift+H**) highlights the selection like a marker pen; the highlight prints in PDF, Word, HTML, EPUB and Markdown (as `<mark>`), and is left out of Final Draft, Fountain and plain text. The **▢** button draws a thin box round the selected words (PDF, Word, HTML, EPUB and Markdown). The **▣** button draws a box round the whole paragraph the cursor is in (Markdown shows it as a quote). The **Ꭺ** button sets the paragraph's first letter large, sunk into the first three lines (PDF, Word, HTML and EPUB). The columns button sets a paragraph beside the one above it, for an original and its translation (PDF, Word as a table, HTML, EPUB and Markdown as a table). Select text for a small floating bar with bold, italic, underline and link; the usual **Ctrl+B / I / U** work too. The first dropdown on the bar sets the **paragraph style** (Body, Chapter heading and any styles you've added). Remember that styles decide how the paragraph prints: see [Styles and formats](Styles-and-Formats).

- **The title** at the top of a chapter is set in your Chapter heading style (font, size, alignment, capitals). Untick **Show title in compile** in the inspector for a document that should not print its title, such as a chapter that starts without one.
- **New chapters** start with an empty title: the title field shows "Untitled chapter" in grey and has the cursor, so you can type the name at once. Until you name it, the binder, corkboard and contents show "Untitled chapter"; the compiled book prints no heading for it.
- **Tab** puts a tab at the cursor; **Shift+Tab** takes one off the start of the paragraph. (In a script, Tab changes the element type instead.)
- **Line breaks**: **Shift+Return** breaks the line without starting a new paragraph (for verse, addresses, a dialogue line split in two). A faint ↵ marks the end of such a line. All export formats keep it, and importing Word, Final Draft and Fountain files keeps their line breaks.
- **Links**: **Ctrl+K** (or the Link button) turns the selected text into a link to a web address or to another note. **Ctrl+click** follows it. Pasting an address links it automatically.
- **Pictures**: **Insert > Image…**, or paste a picture, or drop a picture file onto the page. Right-click a picture for size, position, text wrapping and caption. A small anchor mark sits beside each picture so you can see where it is, even on an otherwise empty line. Click a picture to select it, then drag it to move it elsewhere in the text. A picture typed next to words prints on a line of its own in every export. (Pictures need a saved project, because the file is copied into it.)
- **Footnotes** (prose): **Insert > Footnote** (Ctrl+Alt+F) puts a numbered marker at the cursor and opens a small window to type the note. Click a numbered marker to edit that note again; **Remove note** takes it away (deleting the marker with Backspace does too). Notes are numbered in reading order and print as **endnotes at the end of each chapter**, starting again at 1 in each, in every format; in a PDF you can choose **footnotes at the foot of the page** instead (Compile > Notes). Word footnotes and endnotes and Markdown `[^1]` notes import as notes.
- **Dual dialogue** (scripts): put the cursor in a character cue and press **Dual** beside the paragraph-style box. That speaker now talks at the same time as the one above (the cue, parentheticals and dialogue that follow come with it). In the editor the second speaker is tinted; in the PDF, Word, HTML and plain-text output the two speakers are set side by side. Fountain (`NAME ^`) and Final Draft dual dialogue import and export.
- **Undo / redo**: **Ctrl+Z** and **Ctrl+Shift+Z**. Typing is grouped into steps, so one undo takes back a burst of typing, not one letter. Deleted a document by mistake? **Edit > Undo delete** (or Ctrl+Z when you are not typing in a text box) brings it back with everything that was inside it. Moves and renames in the binder are not undoable.

## Writing a script

Open a screenplay, TV script or stage-play document and the page switches to script layout.

![A TV script document](images/write-script.png)

Each line has an **element type** (Scene heading, Action, Character, Parenthetical, Dialogue, Transition…). The editor indents and capitalises it for you. Transitions sit on the right, except an opening `FADE IN:`, which sits on the left.

- **Tab** moves the current line to the next type; **Shift+Tab** goes back.
- **Ctrl+1, 2, 3…** picks a type directly. The dropdown on the toolbar shows all of them.
- On a Character line, a small popup suggests the names of characters in your [Database](Research-and-Database). Choosing one (Enter or a click) fills the name and moves straight to the dialogue line. **+ New character…** opens a small form with the name already selected, so you can retype it at once.

Script documents have no "chapters" to scroll through: each scene just continues the script. Only a document at the chapter level (an episode or an act) starts a new page when compiled.

## The inspector (right)

- **Document** tab: the title, the **Status**, a **Label**, the **Format**, a **Synopsis** (shows on the corkboard), **Include in compile** (untick to leave this document out of exports), a **Word target** with a progress bar, and statistics (words, pages, reading time).
- **Notes** tab: private notes about this document that are never compiled.
- **Versions** tab: this document's saved snapshots. See [Versions](Versions-Checkpoints-and-Snapshots).

## Your word count

The top-bar meter shows today's progress toward your daily goal. Click it for **Writing statistics**: time spent writing, words added, edited and deleted, plus how your prose reads. Goals are set on the [Project page](Project-Page).

## Reading on: the neighbouring documents

Under the page, a faded strip shows the title and first lines of the **next** document (in the order the book compiles, so it carries on into the next folder; research notes and documents left out of the compile are skipped). Above the page, a strip shows the end of the **previous** document. Click a strip to open that document, with the caret at its start (next) or its end (previous). **Page Down** at the very end of the text opens the next document, **Page Up** at the very start opens the previous one, and **Ctrl/Cmd+Alt+Down / Up** do it from anywhere. Turn the strips and keys off with *Show the neighbouring documents beside the editor* in Settings › Preferences. They are not shown in Focus mode, Paged view or the split view.

## Split view

On the Write page, click **Split view** in the top bar to open a second editor on the right (drag its edge to resize). It starts on the same document as the main editor, with its own scrolling and caret, so you can watch one part of a document while writing another. Use the box at its top to show a different document instead; **Same as the main editor** follows the binder again. Click **Close split view** to put it away. It is off in Focus mode.

## Keeping the writing page beside another page

While you are on Research, Corkboard, Outline, Database or any other page, click **Show Editor** in the top bar. The writing page stays open in a panel on the right (drag its edge to resize) and the page you are on fills the rest. Click **Hide Editor** to close it. The pinned page shows the document you last opened in Write; the Research page keeps its own note, so you can read a note while writing. Limits: the binder and inspector are only shown on the full Write page, Find (Ctrl+F) and picture paste work on the full Write page, and the pin is switched off in Focus mode.

## Grammar check (English)

When the spelling language is English, the Write toolbar has a **Grammar** button next to **Spelling**. It opens a strip under the toolbar that steps through the grammar problems in the open document: use ‹ and › to move (the words are selected in the text), read what is wrong, then click one of the suggested fixes or **Ignore** (for this session). The check waits until you stop typing for a moment.

Tick **Style suggestions** (or Settings › Preferences) to include wordiness, repeated words and readability hints as well as mistakes. In a script only action and dialogue are checked. Spelling stays with the Spelling panel, and nothing leaves your computer.

Grammar checking is for English only for now; with another spelling language the panel says so. The same check is available to scripts and agents as `grammar.check` / `check_grammar`.

## Small helpers

- With nothing written yet a page shows "Begin at the beginning…"; with nothing selected you get **New chapter**.
- **Proofing:** the toolbar button shows the count of problems with Previous and Next buttons that step through them, opening each word's suggestions.
- **Split view:** drag the handle between the two pages to size them.
- **Previous / next document:** a small strip at the foot of the page jumps to the neighbouring documents (Settings turns it off).
- The inspector (right) and the binder (left) appear in Write only; other pages use the whole window.
- **Insert > Image…** and **Insert > Footnote** (Ctrl+Alt+F) are in the Insert menu. The inspector's Document tab lists the pictures in the document.
