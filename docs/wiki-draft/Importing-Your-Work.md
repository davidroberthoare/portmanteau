# Importing your work

Bring an existing manuscript or script into a project with **File > Import Fountain, FDX, DOCX or Text…**.

| File type | Notes |
|---|---|
| **Word (.docx)** | Chapters are found from headings; styles can be mapped to Portmanteau styles; web hyperlinks and PNG/JPEG pictures come across (each picture on its own paragraph, at the size it had in Word). Footnotes and endnotes become notes; tables and other picture types are skipped and listed in the warnings |
| **Final Draft (.fdx)** | Scripts, with their element types, title page and styles |
| **Fountain (.fountain)** | Plain-text screenplays |
| **Plain text (.txt)** | Split into chapters or kept whole |
| **Markdown (.md)** | A `#` heading starts a chapter (or `##` if there is no `#`); bold, italic, strikethrough and web links are kept; a `title:` / `author:` block at the top fills the project details. `[^1]` footnotes become notes. Pictures and tables are skipped (and listed in the warnings); list items keep a bullet or number as plain text |

In the **browser version** the same menu item opens a file chooser (or drop the file on the window), then the same review. Pictures in Word files are not kept there.

**Scripts** (Fountain, Final Draft, Word or text read as a script) come in as **one document per scene**, each titled by its scene heading, so the Corkboard and Outline are useful straight away. A scene ends at the next scene heading, and also after a transition such as `CUT TO:` when something other than a scene heading follows it; an opening `FADE IN:` stays with the first scene. A Fountain `#` act or section becomes an act line at the top of its first scene. Tick off **Split into several documents** to get one document instead. **Add to** lists every folder in your binder (sub-folders indented), so scenes can go straight into a Part or Act folder.

## The review step

Nothing is added until you have looked. A review window shows:

- the **documents** that would be created (you can choose how a long file is split into chapters),
- the **title-page details** found in the file (title, author, contact…) and whether to use them for the project,
- for Word and Final Draft files, a **style mapping**: which of the file's styles become which of Portmanteau's styles. You can change any of them. Bold, italic, underline and strikethrough in a Word file are kept as formatting in the text, including when they come from the file's styles (a Quote style that is italic, say). When none of your styles fits, choose **Create new style “…”** in the list: a style with the same name is added to your project (it starts out looking like Body, so you can restyle it afterwards) and those paragraphs use it.

For a script, **Add the characters in the cues to the Database** adds a Character for every speaker that has no entry yet. (You can do the same any time with **Characters from scripts** on the Database page.) Your choices are remembered for next time. Warnings (for example "a picture could not be read") are listed rather than hidden.

After importing, the new documents appear in the binder, ready to edit. Take a [checkpoint](Versions-Checkpoints-and-Snapshots) first if you are importing into a project you care about.

![The import review for a Word document](images/import-review.png)
