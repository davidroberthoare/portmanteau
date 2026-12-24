//! Stress test: build a very large lorem ipsum project and time the things a
//! writer does with it. See `docs/stress-testing.md`.
//!
//! ```sh
//! cargo run --release -p portmanteau-api --example stress -- make /tmp/big.portmanteau --preset novel
//! cargo run --release -p portmanteau-api --example stress -- measure /tmp/big.portmanteau
//! ```

use std::path::{Path, PathBuf};
use std::time::Instant;

use portmanteau_api::Workspace;
use portmanteau_core::*;
use serde_json::{json, Value};

const USAGE: &str = "usage:
  stress make <folder.portmanteau> [--preset small|novel|heavy] [--chapters N] [--words N]
         [--snapshots N] [--checkpoints N] [--research N] [--items N] [--force]
  stress measure <folder.portmanteau> [--report file.md]";

const WORDS: &str = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor \
incididunt ut labore et dolore magna aliqua enim ad minim veniam quis nostrud exercitation ullamco \
laboris nisi aliquip ex ea commodo consequat duis aute irure in reprehenderit voluptate velit esse \
cillum eu fugiat nulla pariatur excepteur sint occaecat cupidatat non proident sunt culpa qui officia \
deserunt mollit anim id est laborum at vero eos accusamus iusto odio dignissimos ducimus blanditiis \
praesentium voluptatum deleniti atque corrupti quos dolores quas molestias excepturi obcaecati \
cupiditate provident similique mollitia animi fuga harum quidem rerum facilis expedita distinctio \
nam libero tempore cum soluta nobis eligendi optio cumque nihil impedit quo minus quod maxime placeat \
facere possimus omnis voluptas assumenda repellendus temporibus autem quibusdam officiis debitis \
necessitatibus saepe eveniet voluptates repudiandae recusandae itaque earum hic tenetur sapiente \
delectus reiciendis voluptatibus maiores alias consequatur perferendis doloribus asperiores repellat";

const PARAGRAPH_WORDS: usize = 100;
/// Above this, `make` wants `--force`: the whole history is held in memory and rewritten on every save.
const WARN_BYTES: u64 = 2_000_000_000;

/// A small seeded generator, so two runs give the same text.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

struct Lorem {
    rng: Rng,
    words: Vec<&'static str>,
}

impl Lorem {
    fn new() -> Self {
        Self { rng: Rng(0x5EED_CAFE), words: WORDS.split_whitespace().collect() }
    }

    fn sentence(&mut self, words: usize) -> String {
        let mut out = String::new();
        for i in 0..words {
            let word = self.words[self.rng.below(self.words.len())];
            if i == 0 {
                out.extend(word.chars().next().map(|c| c.to_ascii_uppercase()));
                out.push_str(&word[1..]);
            } else {
                out.push(' ');
                out.push_str(word);
            }
        }
        out.push('.');
        out
    }

    fn text(&mut self, words: usize) -> String {
        let mut left = words;
        let mut sentences = Vec::new();
        while left > 0 {
            let n = (6 + self.rng.below(16)).min(left);
            sentences.push(self.sentence(n));
            left -= n;
        }
        sentences.join(" ")
    }

    /// A body paragraph; about one in eight has an italic phrase.
    fn paragraph(&mut self) -> RichParagraph {
        let words = PARAGRAPH_WORDS / 2 + self.rng.below(PARAGRAPH_WORDS);
        let mut paragraph = RichDocument::from_plain_text(&self.text(words), "body").paragraphs.remove(0);
        if self.rng.below(8) == 0 {
            let marked = format!(" {}", self.sentence(5));
            paragraph.content.push(InlineContent::Text(TextRun::with_marks(marked, vec![InlineMark::Italic])));
        }
        paragraph
    }

    fn chapter(&mut self, words: usize) -> RichDocument {
        let count = (words / PARAGRAPH_WORDS).max(1);
        RichDocument { paragraphs: (0..count).map(|_| self.paragraph()).collect() }
    }

    /// Rewrite a few paragraphs, as a day's revision would.
    fn revise(&mut self, content: &mut RichDocument) {
        for _ in 0..3 {
            let at = self.rng.below(content.paragraphs.len());
            content.paragraphs[at] = self.paragraph();
        }
    }
}

#[derive(Clone, Copy)]
struct Spec {
    chapters: usize,
    words: usize,
    snapshots: usize,
    checkpoints: usize,
    research: usize,
    items: usize,
}

fn preset(name: &str) -> Option<Spec> {
    // A manuscript page is taken as about 300 words.
    Some(match name {
        "small" => Spec { chapters: 10, words: 30_000, snapshots: 3, checkpoints: 3, research: 20, items: 30 },
        "novel" => Spec { chapters: 50, words: 300_000, snapshots: 10, checkpoints: 10, research: 200, items: 300 },
        // The most the app keeps: 30 checkpoints (snapshots are capped at 60 per chapter).
        "heavy" => Spec { chapters: 80, words: 300_000, snapshots: 20, checkpoints: 30, research: 500, items: 1_000 },
        _ => return None,
    })
}

fn run(ws: &mut Workspace, command: &str, payload: Value) -> Value {
    let reply = ws.execute(command, payload);
    assert!(reply.ok, "{command}: {}", reply.message);
    reply.data
}

fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    };
    entries.flatten().map(|e| folder_size(&e.path())).sum()
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// Peak memory of this process so far (Linux only).
fn peak_memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = status.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok());
    kb.map_or_else(|| "unknown".into(), |kb| mb(kb * 1024))
}

fn make(dir: &Path, args: &[String]) -> Result<(), String> {
    let name = option(args, "--preset").unwrap_or("novel");
    let mut spec = preset(name).ok_or(USAGE)?;
    for (flag, field) in [
        ("--chapters", &mut spec.chapters),
        ("--words", &mut spec.words),
        ("--snapshots", &mut spec.snapshots),
        ("--checkpoints", &mut spec.checkpoints),
        ("--research", &mut spec.research),
        ("--items", &mut spec.items),
    ] {
        if let Some(value) = option(args, flag) {
            *field = value.parse().map_err(|_| format!("{flag} needs a number"))?;
        }
    }
    if dir.exists() {
        return Err(format!("{} already exists; choose a new folder", dir.display()));
    }
    spec.chapters = spec.chapters.max(1);

    let started = Instant::now();
    let mut lorem = Lorem::new();
    let mut ws = Workspace::new_project("Stress test", ProjectKind::Novel);
    // Otherwise every word is a spelling mistake, which no real manuscript is.
    for word in WORDS.split_whitespace() {
        run(&mut ws, "spell.ignore", json!({ "word": word }));
    }

    let contents = ws.project.folder_id("Contents");
    let mut chapters = Vec::new();
    for n in 1..=spec.chapters {
        let id = ws.project.add_document(contents.clone(), format!("Chapter {n}"), DocKind::Chapter, Medium::Prose);
        let content = lorem.chapter(spec.words / spec.chapters);
        let doc = ws.project.document_mut(&id).expect("just added");
        doc.content = content;
        doc.synopsis = RichDocument::from_plain_text(&lorem.text(40), "body");
        chapters.push(id);
    }
    for n in 1..=spec.research {
        let body = (0..5).map(|_| lorem.text(80)).collect::<Vec<_>>().join("\n");
        run(&mut ws, "research.add", json!({ "title": format!("Note {n}: {}", lorem.sentence(3)), "body": body }));
    }
    let kinds = ["Character", "Place", "Prop"];
    for n in 1..=spec.items {
        run(&mut ws, "item.add", json!({ "kind": kinds[n % kinds.len()], "title": format!("{} {n}", lorem.sentence(2)), "notes": lorem.text(60) }));
    }
    // A year of daily writing, for the statistics page.
    for day in 0..365 {
        let date = format!("2026-{:02}-{:02}T10", day / 31 % 12 + 1, day % 28 + 1);
        run(&mut ws, "stats.record", json!({ "hour": date, "doc": chapters[day % chapters.len()], "typing_secs": 1800, "added": 700, "edited": 200 }));
    }

    let manuscript: u64 = ws.project.documents.iter().map(|d| serde_json::to_string(&d.content).map_or(0, |s| s.len() as u64)).sum();
    // Each checkpoint holds the manuscript and every snapshot taken before it.
    let estimate = manuscript * spec.snapshots.min(60) as u64
        + manuscript * spec.checkpoints.min(30) as u64 * (2 + spec.snapshots.min(60) as u64) / 2;
    println!("Manuscript: {} words, {} as JSON. History will be about {}.", ws.project.words(), mb(manuscript), mb(estimate));
    if estimate > WARN_BYTES && !args.iter().any(|a| a == "--force") {
        return Err(format!("That is over {}; add --force if this machine has the memory and disk for it", mb(WARN_BYTES)));
    }

    // Snapshots and checkpoints are interleaved, as over months of work.
    let rounds = spec.snapshots.max(spec.checkpoints);
    let due = |total: usize, round: usize| total * (round + 1) / rounds > total * round / rounds;
    for round in 0..rounds {
        if due(spec.snapshots, round) {
            for id in &chapters {
                let doc = ws.project.document_mut(id).expect("chapter");
                doc.snapshot(format!("Draft {}", round + 1), "");
                lorem.revise(&mut doc.content);
            }
        }
        if due(spec.checkpoints, round) {
            ws.project.checkpoint(format!("Checkpoint {}", round + 1), "manual");
        }
        println!("history: round {}/{rounds}, {:.0} s, peak memory {}", round + 1, started.elapsed().as_secs_f32(), peak_memory());
    }

    let saving = Instant::now();
    run(&mut ws, "project.save", json!({ "path": dir.display().to_string() }));
    println!("Saved {} ({}) in {:.1} s; total {:.1} s", dir.display(), mb(folder_size(dir)), saving.elapsed().as_secs_f32(), started.elapsed().as_secs_f32());
    Ok(())
}

struct Report {
    lines: Vec<String>,
}

impl Report {
    fn say(&mut self, line: String) {
        println!("{line}");
        self.lines.push(line);
    }

    /// Time one command and the size of the answer the interface would receive.
    fn time(&mut self, ws: &mut Workspace, what: &str, command: &str, payload: Value) -> Value {
        let started = Instant::now();
        let reply = ws.execute(command, payload);
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        let size = serde_json::to_string(&reply).map_or(0, |s| s.len() as u64);
        let failed = if reply.ok { String::new() } else { format!(" FAILED: {}", reply.message) };
        self.say(format!("| {what} | `{command}` | {ms:.0} | {}{failed} |", mb(size)));
        reply.data
    }

    fn step(&mut self, what: &str, step: impl FnOnce() -> Result<String, String>) {
        let started = Instant::now();
        let note = step().unwrap_or_else(|e| format!("FAILED: {e}"));
        self.say(format!("| {what} |  | {:.0} | {note} |", started.elapsed().as_secs_f64() * 1000.0));
    }
}

fn measure(dir: &Path, args: &[String]) -> Result<(), String> {
    let mut report = Report { lines: Vec::new() };
    let started = Instant::now();
    let mut ws = Workspace::open(dir)?;
    let open_ms = started.elapsed().as_secs_f64() * 1000.0;

    let snapshots: usize = ws.project.documents.iter().map(|d| d.snapshots.len()).sum();
    report.say(format!(
        "## {} words, {} documents, {} database entries, {snapshots} snapshots, {} checkpoints\n",
        ws.project.words(), ws.project.documents.len(), ws.project.items.len(), ws.project.checkpoints.len()
    ));
    let parts = ["documents", "snapshots", "checkpoints", "items", "project.json"];
    let sizes: Vec<String> = parts.iter().map(|p| format!("{p} {}", mb(folder_size(&dir.join(p))))).collect();
    report.say(format!("On disk: {} ({})\n", mb(folder_size(dir)), sizes.join(", ")));
    report.say("| Action | Command | ms | Answer size / note |\n| --- | --- | ---: | --- |".into());
    report.say(format!("| Open the project |  | {open_ms:.0} |  |"));

    // Everything saved goes to a scratch copy, never back into the project measured.
    let scratch: PathBuf = dir.with_extension("measuring");
    if scratch.exists() {
        return Err(format!("{} is in the way; delete it first", scratch.display()));
    }
    let chapter = ws.project.manuscript_documents().iter().rfind(|d| d.kind == DocKind::Chapter).map(|d| d.id.clone()).ok_or("No chapter")?;

    let doc = report.time(&mut ws, "Open a chapter", "document.get", json!({ "id": chapter }));
    let mut content = doc["content"].clone();
    content["paragraphs"].as_array_mut().ok_or("no paragraphs")?.push(json!({ "style_id": "body", "content": [{ "type": "text", "text": "Typed.", "marks": [] }] }));
    report.time(&mut ws, "Typing pause: save the chapter", "document.update", json!({ "id": chapter, "content": content }));
    report.time(&mut ws, "Typing pause: window reloads", "project.info", json!({}));
    report.time(&mut ws, "Typing pause: window reloads", "document.list", json!({}));
    report.time(&mut ws, "Typing pause: window reloads", "stats", json!({}));

    report.time(&mut ws, "Take a snapshot", "document.snapshot", json!({ "id": chapter }));
    let list = report.time(&mut ws, "Versions page", "project.snapshots", json!({}));
    report.time(&mut ws, "Versions page", "project.checkpoints", json!({}));
    if let Some(snap) = list.as_array().and_then(|l| l.iter().find(|s| s["document_id"] == chapter.as_str())) {
        report.time(&mut ws, "Compare a snapshot", "snapshot.diff", json!({ "document_id": chapter, "id": snap["id"] }));
    }
    report.time(&mut ws, "Search the project", "search.find", json!({ "query": "dolor" }));
    report.time(&mut ws, "Statistics page", "stats.activity", json!({}));
    report.time(&mut ws, "Analyse the prose", "stats.analysis", json!({}));
    report.time(&mut ws, "Spell check a chapter", "spell.check", json!({ "id": chapter }));
    report.time(&mut ws, "Paged view of a chapter", "export.layout", json!({ "document": chapter }));

    report.step("Safety copy (every 2 minutes while unsaved)", || ws.recovery_bytes().map(|b| mb(b.len() as u64)));
    let save_to = scratch.join("saved.portmanteau");
    report.step("Save (first, to a new folder)", || ws.save(Some(save_to.clone())).map(|_| String::new()));
    report.step("Save again", || ws.save(None).map(|_| mb(folder_size(&save_to))));

    let out = scratch.join("exports").display().to_string();
    for format in ["PDF", "EPUB", "DOCX"] {
        report.time(&mut ws, &format!("Export {format} (takes a checkpoint)"), "export.run", json!({ "format": format, "path": out }));
    }
    report.time(&mut ws, "Save a checkpoint", "project.checkpoint", json!({ "label": "Measured" }));
    let checkpoint = ws.project.checkpoints.last().map(|c| c.id.clone());
    if let Some(id) = checkpoint {
        report.time(&mut ws, "Compare the oldest checkpoint", "checkpoint.diff", json!({ "id": id, "document": chapter }));
        report.time(&mut ws, "Restore the oldest checkpoint", "project.restore_checkpoint", json!({ "id": id }));
    }
    report.say(format!("\nPeak memory: {}", peak_memory()));

    drop(ws);
    std::fs::remove_dir_all(&scratch).map_err(|e| e.to_string())?;
    if let Some(path) = option(args, "--report") {
        std::fs::write(path, report.lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match (args.first().map(String::as_str), args.get(1)) {
        (Some("make"), Some(dir)) => make(Path::new(dir), &args),
        (Some("measure"), Some(dir)) => measure(Path::new(dir), &args),
        _ => Err(USAGE.to_string()),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
