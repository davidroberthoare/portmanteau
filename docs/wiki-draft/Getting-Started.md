# Getting started

## Installing

Download the file for your system from the Releases page.

- **Mac:** open the `.dmg` and drag **Portmanteau** onto the **Applications** shortcut, then open it from Applications. The first time, macOS warns that it can't verify the developer (the app isn't signed with a paid Apple certificate). Right-click the app, choose **Open**, then **Open** again; or use **System Settings > Privacy & Security > Open Anyway**. Run it from Applications rather than from the disk image or a download folder, or the in-app update can't replace it.
- **Windows:** run the `-setup.exe` installer. If SmartScreen says "Windows protected your PC", choose **More info > Run anyway**.
- **Linux:** install the `.deb`, or make the `.AppImage` executable and run it.

When a new version is out, an **Update available** button appears in the top bar (or use **Help > Check for Updates…**); it downloads, checks and installs the new version from inside the app. Version 0.6.1 and earlier can't do this: install the newer version by hand once.

## Your first launch

The first time you open Portmanteau it shows a small **welcome project**: instructions plus a sample of each kind of document. It is held in memory, so feel free to click around and change things. Use **File > Save As** (Ctrl+S) when you want to keep a project of your own.

On later launches Portmanteau reopens the project you had open last time.

## The window

![The window, labelled by area](images/view-write.png)

- **Top bar**: the menus (File, Edit, View, Insert, Help), your daily word-count meter, and a **Compile** button.
- **Rail** (the column of icons on the far left): switches between the main views. From the top: Write, Corkboard, Outline, Research, Search, Database, Versions, Project, Compile. Settings (the cog) and Help sit at the bottom.
- **Binder** (Write view, left): the tree of everything in your project.
- **Editor** (middle): where you write.
- **Inspector** (Write view, right): details about the document you are in: status, label, synopsis, word target, statistics. It has Document, Notes and Versions tabs.
- **Status bar** (bottom): whether your changes are saved, and the word total for the whole project.

You can hide the binder and inspector from the View menu, and **Focus mode (F11)** hides both so only the page is left.

## Making and opening projects

Everything is under the **File** menu: new project, Open project…, Open recent, Save, Save As, Import…, and (for sharing or backing up) **Export project as zip…** and **Open project zip…**.

A new novel starts with a **Copyright** page and **Dedication** in Front Matter and **Acknowledgements** and **About the author** in Back Matter, each with `[blanks]` to fill in. They are ordinary documents: edit them or delete the ones you don't want. Only Copyright is printed until you tick **Include in compile** on the others.

Every new project opens on a first document in **Contents**, ready to type in:

- **Novel** and **Mixed**: a blank chapter.
- **Film** and **TV**: **Scene 1**, with `FADE IN:`, a scene heading (`INT/EXT. LOCATION`) and an action line to write over.
- **Theatre**: **Scene 1**, with `Act 1`, `Scene 1` and the stage direction `Lights up.`

A saved project is a **folder** ending in `.portmanteau`. Inside are small readable files: one per document, named after its title (in any language) and holding its text one paragraph to a line, so you can open it in any text editor or compare versions with git, plus the project's settings and any pictures or research files you attached. You can back it up, copy it or put it in a synced folder like any other folder.

## How saving works (please read this one)

- **Nothing is written over your project unless you say so.** Press **Ctrl+S** (File > Save). This is deliberate: a change you decide you don't want never reaches your file.
- **Quitting asks.** If you close the window with unsaved changes you are asked: Save, Don't save, or Cancel. Starting a new project or opening another one asks the same question when the open project has unsaved changes.
- **It remembers where you were.** Reopening a saved project returns you to the screen, document, zoom, Paged/Continuous choice, inspector tab and cursor position you left.
- **There is a safety copy.** While you have unsaved changes, Portmanteau keeps a copy of your project off to the side, refreshed every two minutes. If the app stops unexpectedly, the next launch offers to bring those changes back. Saving, or choosing Don't save, removes the copy.
- **Checkpoints and snapshots** are different again: they are saved *versions* inside your project. See [Versions](Versions-Checkpoints-and-Snapshots).

## Next

Read [Key ideas](Key-Ideas): it explains the binder, formats and compiling, which are the parts that work differently from a word processor.
