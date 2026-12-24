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

**Restoring** a checkpoint rolls the *whole project* back, except your snapshots and your list of checkpoints, and first saves a checkpoint of what you are leaving. Restoring a snapshot replaces that document's text without keeping a copy, so take a snapshot first if you might want it again. A chapter you deleted comes back from a checkpoint without its old snapshots.

## Automatic versions

Portmanteau also saves versions by itself:

- a **snapshot** of each document on every day you write in it, holding the text as you left it that day;
- a **checkpoint** of the whole project every seven writing days.

A *writing day* is a day on which you changed some text; days you don't write don't count. Under **Settings > Preferences > Automatic versions** you can change these, add triggers for hours of writing or words changed (whichever comes first), or switch any of them off.

Automatic versions thin out as they age: all are kept for your last seven writing days, then one a day for three months, then one a week. Versions you make yourself are never removed. The checkpoint taken at each export counts as automatic.

The Versions page shows how much room the history takes. **Delete** removes one version; **Tidy old versions** thins the automatic ones harder, after telling you how many will go.
