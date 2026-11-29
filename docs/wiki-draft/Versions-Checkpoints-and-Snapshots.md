# Versions: checkpoints and snapshots

"Nothing is lost." Portmanteau keeps saved versions *inside* your project, in two sizes.

![The Versions view](images/view-history.png)

| | **Checkpoint** | **Snapshot** |
|---|---|---|
| Captures | The **whole project** at that moment | **One document** |
| Take one with | **File > Save checkpoint**, or the button on the Versions page | **Edit > Take snapshot**, the binder's right-click menu, or the inspector's Versions tab |
| Good for | Before a big restructure, at the end of a draft | Before rewriting one chapter or scene |
| Name | Type a label on the Versions page (or leave it for a date and time) | The same |

Neither of these is the same as **Save** (Ctrl+S), which writes your project to disk. Checkpoints and snapshots are *copies kept inside* the project, so they travel with it when you save, copy or zip it.

## The Versions page

- **Save a checkpoint** at the top.
- A bar chart of **words written over the last fourteen days**.
- **Project checkpoints** (left): each with its date, word count and a **Restore** button.
- **Document snapshots** (right): grouped by document, newest first (tagged "latest"). **Compare** shows what changed against the current text, paragraph by paragraph. Each run of changed paragraphs is numbered ("Change 1") and has an **Undo this change** button: it puts just those paragraphs back the way the old version had them and keeps your other changes (the text as it was just before is saved as a new version, so even that can be undone). **Restore** brings the whole old version back.

**Restoring replaces what is there now, and does not keep a copy of it.** A restored document goes back to exactly that version; a restored checkpoint rolls the *whole project* back (your list of checkpoints is kept). So take a snapshot or checkpoint of the current state first if you might want it again. Restoring doesn't save to disk by itself: if you change your mind straight away, you can close without saving (see [Getting started](Getting-Started)).

**Limits:** each document keeps its 60 most recent snapshots, and the project keeps its 30 most recent checkpoints. Older ones are dropped.
