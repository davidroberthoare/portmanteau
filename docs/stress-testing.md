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

## After the fixes, same day

Page counts are remembered per chapter and recounted at most every 30 seconds in the
desktop app, the safety copy is written off the project lock, and checkpoints store each
version of a chapter once without the snapshots.

| | 500k before | 500k after | heavy before | heavy after |
| --- | ---: | ---: | ---: | ---: |
| Project on disk | 328 MB | 92 MB | 963 MB | 142 MB |
| Open (core) | 0.9 s | 0.2 s | 2.4 s | 0.3 s |
| Start to text on screen | 7.8 s | 4.1 s | 7.9 s | 4.1 s |
| Busy after each typing pause | 2.2 s | 0.12 s | 1.5 s | 0.12 s |
| Safety copy (in the background now) | 6.5 s | 1.5 s | 10 s | 2.3 s |
| Save | 1.1 s | 0.4 s | 3.2 s | 0.6 s |

Still slow in a very long book: opening another chapter (about 1.8 s), the Compile page
(about 1 s) and exporting a PDF (up to 4 s). Scripts are still counted whole.

## Not covered

Long screenplays, pictures and research attachments, comments, sharing and merging, months
of real editing, Windows, macOS, the browser version, and slower machines. Lorem ipsum
compresses better than English, so zip and safety-copy sizes are probably optimistic.
