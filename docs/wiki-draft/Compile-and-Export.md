# Compile and export

Compiling turns the documents in your binder into one finished file. If this is new to you, read [Key ideas](Key-Ideas) first: it explains why your project is many small documents and why the look of the output is set separately from the writing.

![The Compile view](images/view-compile.png)

The Compile view has three columns: the **output format** list on the left, the **settings** in the middle, and a **live preview** of the real pages on the right. You can also open it from the **Compile** button in the top bar, or with **Ctrl+Shift+E**. After the first time, the top-bar Compile button compiles again with the same settings.

## 1. Choose an output

| Output | Use it for |
|---|---|
| **PDF** | A print-ready manuscript or screenplay |
| **EPUB** | An ebook for readers and stores |
| **DOCX** | A Word file, for editors and agents who want one |
| **FDX** | A Final Draft file (scripts) |
| **Fountain** | Plain-text screenplay format (scripts) |
| **HTML** | A web page |
| **Markdown** | Plain text with simple markup |
| **TXT** | Plain text |
| **Bundle** | The whole project as one portable file |

Each output remembers its own settings, so your PDF manuscript and your EPUB can look completely different from the same words.

## 2. Where it goes

Pick a **folder** (Browse… opens a chooser) and a **filename**. Leave the folder blank to use an `exports` folder. Press **Compile**. When it finishes, a notice names the file; click it to open it.

## 3. Contents: what goes in

![The Contents tab](images/view-compile.png)

- **Include**: what goes into the file.

  | Choice | What you get |
  | --- | --- |
  | **Everything** | Front matter, the Contents folder and back matter |
  | **All contents** | The Contents folder only |
  | **Scripts only** / **Prose only** | One or the other, from the Contents folder |
  | **Front matter** / **Back matter** | Just those pages |
  | **Research** | Every research note |

  Documents with **Include in compile** unticked (in the inspector or the Outline) are left out, except under **Research**, which takes every note.
- A project with both prose and scripts gets **one file for each kind**, because a book and a script are laid out differently. The preview shows the first.
- **Notes** (PDF): footnotes print **at the end of each chapter** (the default, in every format) or **at the foot of the page** their marker is on (PDF only; the line carrying a note moves to the next page if the note would not fit). Other formats always print endnotes; in an **EPUB** (and HTML) each note marker is a link and the note a footnote element, so e-readers that support it show the note as a popup when you tap the number.
- **Also include**: the **Title page** and a **Table of contents** (with options for its heading, **Place after** — straight after the title page, or after any front-matter page such as the copyright or dedication — whether page numbers show, and dots between title and number). **Entries** chooses the wording: as the chapter headings print ("Chapter 3"), the chapter titles, or numbered titles ("3. The Tide"). To leave one document out of the list while it still prints, untick **List in Contents** in the inspector. In a PDF every entry is a clickable link to its page.
- For scripts: **Script title page**, **Scene numbers**, **Include synopses**, **Include author notes**, and **Write each script as its own file** (useful when one project holds several scripts).
- For formats that can have links (HTML, EPUB, Markdown, DOCX): **Write links as links**.

The title page is built from the details on the [Project page](Project-Page).

## 4. Layout: the pages

![The Layout tab](images/compile-layout.png)

- **Paper**: US Letter by default; others are available. Script spacing scales with the paper width.
- **Book margins** (different inside and outside edges), **Start chapters on right-hand pages**, and **Custom margins** if you want to set them yourself.
- **Include a cover**: uses the cover from the Project page, or **Choose another…** for this output only.
- **Reset this format to base style** drops this format's own settings and starts again from the project's styles.
- **Headers & footers**: **Page numbers** (with a numbering style and a starting number), **Different left-hand and right-hand pages**, **Different first page of each part**, and where the body starts counting from page 1.

## 5. Styles: fonts, sizes and spacing

![The Styles tab](images/compile-styles.png)

A **Global font** applies to every style that doesn't set its own. Below it, choose a **Type** (Prose manuscript, Screenplay…) and a **Style** (Body, Chapter heading, Dialogue…), then set its font, size, line spacing, alignment, indents, spacing before and after, capitals and italics. These are *this output's* styles. Your starting defaults live in Settings > Display. More in [Styles and formats](Styles-and-Formats).

## The live preview

The preview draws the output's actual pages, not an approximation. Use **Prev / Next**, or the **Section** dropdown to jump (title page, contents, each chapter). The page count at the top (and in the inspector, binder and Outline) comes from the same layout. It updates a moment after you stop typing.

## Tips

- Compile often as you write: it's a quick way to see what your pages really look like.
- Writing a novel and a script in one project? Compile twice, once "as" each kind.
- Check **Contents** before sending a manuscript out: that research notes and your author notes are not ticked.

## Comments in a Word file

When compiling to **Word**, tick **Comments, for an editor to answer in Word** and your comments go with the manuscript. Bring the editor's file back with **File › Open what someone sent back…**. See [Sharing with others](Sharing-with-Others).

## Setting up a format

Compile shows the options on the left and a live page preview on the right, the way Word's Print page does. For PDF and Word you also get:

- **Margins:** automatic, or your own top, bottom, left and right.
- **Headers, footers and page numbers:** number style (1, i, I), first number, restart at the body, different left/right and first pages, and three slots (left, centre, right) for header and footer text, with fields such as the page number, title, author and chapter.
- **Type for this format:** pick an element (body, chapter heading, scene heading, dialogue…) and set its font, size, spacing, indents, alignment, capitals, bold, italic and underline for this format only.
- **Contents:** its heading, which entries it lists, and where it goes (right after the title page, or after a front-matter page you pick).
- **Preview** (EPUB): a pretend e-reader beside the settings shows the book's own pages. Turn them with the arrows, the keyboard or a click on the screen (the left third goes back), or switch to **Scroll** to read it as one long column. You can jump to a part, change the text size, and choose a light, sepia or dark screen. It is a close guide, not an exact copy: real e-readers may use their own fonts, sizes and styles, and break pages in different places.
- **Cover picture** (EPUB): switch it on, choose or remove the picture.
