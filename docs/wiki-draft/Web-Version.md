# The web version

Portmanteau also runs in a web browser, with nothing to install: **https://davidroberthoare.github.io/portmanteau/app/**

It is the same program as the desktop one, with the same pages and the same shortcuts. Everything runs inside the page on your computer. Nothing you write is uploaded anywhere, and it keeps working offline once the page has loaded.

## Where your project lives

- Your project is kept **inside the browser** and saved a moment after every change, so closing the tab loses nothing. Open the page again in the same browser and your project is there.
- You can keep **several projects** in the browser: **File › New project…** adds one, and **File › Projects in this browser…** lists them so you can open or remove one. To keep a copy somewhere safe, use **File › Export project as zip…**: the zip downloads like any file. **File › Open project zip…** (or **Open project…**) brings one back. A zip from the desktop app opens in the browser, and the other way round.
- **Clearing the browser's site data deletes the project.** Export a zip now and then, especially in Safari on iPhone and iPad, which can clear storage of sites you have not visited for a while.
- **Save** and **Save as…** in the web version do the obvious thing: Save confirms the copy in the browser; Save as downloads a zip.

## What works

Pictures, cover pictures and research attachments, writing in prose and script, the binder, corkboard, outline, research notes, the database, search and replace, versions and checkpoints, spelling and grammar, statistics, themes and languages, importing Fountain, Final Draft, Word and text files, and **Compile and export** to PDF, EPUB, Word and the other formats, which download when ready.

## Reading a copy someone sent you

Open it with **File › Open project zip…**. See [Sharing with others](Sharing-with-Others).

## Limits

Clicking **Open** on a research attachment downloads the file instead of opening it in another program. Dragging a picture file onto the text is not supported; use **Insert › Image…**.

## How it is built (for the curious)

The same React interface as the desktop app, plus the same Rust engine compiled to WebAssembly and running in a background worker so that exporting never freezes typing. Developers: see `docs/web-build.md` in the code repository.
