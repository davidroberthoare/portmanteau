//! What the Tauri editor relies on: saving a whole RichDocument, editor CSS,
//! and the fixtures the web side round-trips.

use portmanteau_api::Workspace;
use serde_json::{json, Value};

fn first_prose_id(ws: &mut Workspace) -> String {
    let rows = ws.execute("document.list", json!({}));
    rows.data.as_array().unwrap().iter().find(|r| r["kind"] == "Chapter").unwrap()["id"].as_str().unwrap().to_string()
}

#[test]
fn a_whole_rich_document_can_be_saved_and_read_back() {
    let mut ws = Workspace::demo();
    let id = first_prose_id(&mut ws);
    let content = json!({"paragraphs": [
        {"style_id": "body", "content": [{"type": "text", "text": "Plain "}, {"type": "text", "text": "bold", "marks": ["bold"]}]},
        {"style_id": "body", "content": []}
    ]});
    let saved = ws.execute("document.update", json!({"id": id, "content": content}));
    assert!(saved.ok, "{}", saved.message);
    let got = ws.execute("document.get", json!({"id": id}));
    assert_eq!(got.data["content"], content);
}

#[test]
fn a_malformed_document_is_refused_and_changes_nothing() {
    let mut ws = Workspace::demo();
    let id = first_prose_id(&mut ws);
    let before = ws.execute("document.get", json!({"id": id})).data;
    let bad = ws.execute("document.update", json!({"id": id, "content": {"paragraphs": [{"nope": 1}]}}));
    assert!(!bad.ok);
    assert_eq!(ws.execute("document.get", json!({"id": id})).data, before);
}

#[test]
fn style_css_answers_for_a_document() {
    let mut ws = Workspace::demo();
    let id = first_prose_id(&mut ws);
    let css = ws.execute("style.css", json!({"id": id}));
    assert!(css.ok, "{}", css.message);
    assert!(css.data["css"].as_str().unwrap().contains("p[data-style=\"body\"]"));
    assert_eq!(css.data["sheet"]["default_style"], "body");
    assert!(!ws.execute("style.css", json!({})).ok);
}

/// Every document of the demo and welcome projects, as JSON for the web tests.
/// `UPDATE_TS_FIXTURES=1` rewrites them; otherwise a stale file fails the test.
#[test]
fn editor_fixtures_are_current() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tauri/tests/fixtures");
    let update = std::env::var("UPDATE_TS_FIXTURES").is_ok();
    let mut wanted = serde_json::Map::new();
    for (name, mut ws) in [("demo", Workspace::demo()), ("welcome", Workspace::welcome())] {
        let rows = ws.execute("document.list", json!({})).data;
        for (index, row) in rows.as_array().unwrap().iter().enumerate() {
            let id = row["id"].as_str().unwrap();
            let doc = ws.execute("document.get", json!({"id": id})).data;
            let title = row["title"].as_str().unwrap_or("");
            for field in ["content", "synopsis", "notes"] {
                if doc[field]["paragraphs"].as_array().is_some_and(|p| !p.is_empty()) {
                    wanted.insert(format!("{name}/{index}/{field} ({title})"), doc[field].clone());
                }
            }
        }
    }
    let text = serde_json::to_string_pretty(&Value::Object(wanted)).unwrap() + "\n";
    let file = dir.join("rich-documents.json");
    if update {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, &text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap_or_default(), text, "stale fixtures: run with UPDATE_TS_FIXTURES=1");
}

#[test]
fn item_list_returns_the_cast_and_filters_by_kind() {
    let mut ws = Workspace::demo();
    let all = ws.execute("item.list", json!({}));
    assert!(all.ok, "{}", all.message);
    let n = all.data["items"].as_array().unwrap().len();
    assert!(n > 0);
    let characters = ws.execute("item.list", json!({"kind": "Character"}));
    let list = characters.data["items"].as_array().unwrap();
    assert!(!list.is_empty() && list.len() <= n);
    assert!(list.iter().all(|i| i["kind"] == "Character"));
    assert!(!ws.execute("item.list", json!({"kind": "Nonsense"})).ok);
}
