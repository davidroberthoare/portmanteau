# Styles and formats

The idea: **each paragraph has a named style, and the style decides how it looks in the finished output.** You don't format paragraphs by hand; you change the style and every paragraph using it changes.

## Three levels

1. **Settings > Display** holds the **defaults** that every *new* project starts with.
2. Each **project** has its own copy of those styles, so changing the defaults later doesn't alter an old project. (Settings has a button to copy the defaults into the current project when you want that.)
3. **Compile > Styles** lets one *output* (say your EPUB) override a style's font, size and spacing, without touching the others.

![Compile > Styles](images/compile-styles.png)

## What a style controls

Font, size, line spacing ("leading"), alignment (left, centre, right, justified), left and right indents, first-line indent, space before and after, all-caps and italics. Setting a style's font to **(inherit)** means "use the Global font".

## Prose styles

A prose document normally uses **Body** for paragraphs and **Chapter heading** for headings. Add your own with **New style** (for example "Epigraph" or "Letter"). Apply a style from the dropdown on the formatting bar while you write. Any style with "heading" in its name prints bold.

## Script styles

Scripts use **element types** instead: Scene heading, Action, Character, Parenthetical, Dialogue, Transition, Shot, and, for stage plays, Act, Scene and Stage direction. Each has its own layout, set per script format (Screenplay, TV script, Stage play), so a screenplay and a stage play can look very different from each other.

## Why do it this way?

- Redesign the book in one place, not 40 chapters.
- The same project compiles to different outputs, each looking right for its purpose.
- What you see while writing is for comfort; the real pages are always visible in **Paged** view and the Compile preview.

## Which settings each format uses

PDF, EPUB, HTML and DOCX set the text in a style's own look: font, size, leading, indents, spacing, alignment, bold, italic, underline, strikethrough and all caps. Markdown, plain text, Fountain and Final Draft have no fonts or pages, so in Compile only **All caps** applies to them.

## The sample page

Settings > Styles shows the options on the left and, on the right, one sample page that uses every style of the writing mode, so you see them in context next to each other. The style you are editing is outlined.
