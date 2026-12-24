# Stress testing

Two tools for finding out how Portmanteau copes with a very large project. Neither runs
with the normal tests.

## Make a big project

From `app/`:

```sh
cargo run --release -p portmanteau-api --example stress -- make /tmp/big.portmanteau --preset novel
```

| Preset | Words | Chapters | Snapshots per chapter | Checkpoints | Research notes | Database entries | On disk |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `small` | 30,000 | 10 | 3 | 3 | 20 | 30 | 4 MB |
| `novel` | 300,000 | 50 | 10 | 10 | 200 | 300 | 200 MB |
| `heavy` | 300,000 | 80 | 20 | 30 | 500 | 1,000 | 960 MB |

Change any number with `--chapters`, `--words`, `--snapshots`, `--checkpoints`,
`--research`, `--items`. Above about 2 GB of history it asks for `--force`. The text is
lorem ipsum, added to the project's ignored words so it is not all marked as misspelt.

The result is an ordinary project: open it in the app and try it by hand.

## Time the core, then the window

```sh
cargo run --release -p portmanteau-api --example stress -- measure /tmp/big.portmanteau --report /tmp/big.md

cd tauri && npm run tauri build -- --no-bundle
STRESS_PROJECT=/tmp/big.portmanteau node e2e/stress.mjs
```

Neither changes the project. The window check opens a real window for a minute or two.
It opens "Chapter 50" first (`STRESS_DOC` names another).

## Results, 2026-12-23

Release build, 12-core Linux desktop, 30 GB of memory. "500k" is
`--preset novel --words 500000 --chapters 80`. The app counts 300,000 words as about 600
pages and 500,000 as about 1,000.

| | 30k | 300k | 300k heavy | 500k |
| --- | ---: | ---: | ---: | ---: |
| Project on disk | 4 MB | 203 MB | 963 MB | 328 MB |
| of which checkpoints | 3 MB | 175 MB | 909 MB | 282 MB |
| Open (core) | 0.01 s | 0.6 s | 2.4 s | 0.9 s |
| Start to text on screen |  | 6.0 s | 7.9 s | 7.8 s |
| Keystroke to screen, typical |  | 12 ms | 19 ms | 21 ms |
| Busy after each typing pause | 0.1 s | 1.4 s | 1.5 s | 2.2 s |
| Safety copy, every 2 minutes | 0.05 s | 4.3 s | 10 s | 6.5–7 s |
| Save | 0.02 s | 0.7 s | 3.2 s | 1.1 s |
| Export PDF | 0.2 s | 2.6 s | 3.4 s | 4.3 s |
| Save a checkpoint | 0.01 s | 0.3 s | 0.9 s | 0.4 s |
| Memory, window |  | 0.8–1.0 GB | 1.5–1.7 GB | 1.0–1.2 GB |

Typing itself, search, the database, research, corkboard, outline and Versions pages all
stay quick.

## What needs fixing, in order

1. **The safety copy.** `recovery_keep` (`tauri/src-tauri/src/bridge.rs`) zips the whole
   project, all history included, while holding the project lock. It is not an `async`
   command, so Tauri runs it on the window's main thread. Expect a stall of several
   seconds every two minutes while there are unsaved changes. The stall was timed, but
   what it feels like while typing has not been checked by hand.
2. **Page counting after every pause.** `document.list` and `stats` each lay out the whole
   manuscript (`portmanteau_export::page_counts`), and both run after every save from the
   editor. Cache the counts per document, or count less often.
3. **Checkpoint size.** Each checkpoint holds every chapter and every snapshot. Leaving
   snapshots out, and storing an unchanged chapter once, would remove most of the disk
   use and most of the cost of saving.
4. **The limits drop history silently.** 60 snapshots per chapter and 30 checkpoints; the
   oldest goes, whether the writer named it or not. Exports take checkpoints too.

## Not covered

Long screenplays, pictures and research attachments, comments, sharing and merging, months
of real editing, Windows, macOS, the browser version, and slower machines. Lorem ipsum
compresses better than English, so zip and safety-copy sizes are probably optimistic.
