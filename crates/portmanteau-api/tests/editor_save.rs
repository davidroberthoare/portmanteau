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
    // A Windows checkout may turn the fixture's line endings into CRLF.
    assert_eq!(std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n"), text, "stale fixtures: run with UPDATE_TS_FIXTURES=1");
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

#[test]
fn an_item_is_read_with_its_appearances_and_can_be_deleted() {
    let mut ws = Workspace::demo();
    let first = ws.execute("item.list", json!({})).data["items"][0]["id"].as_str().unwrap().to_string();
    let got = ws.execute("item.get", json!({"id": first}));
    assert!(got.ok, "{}", got.message);
    assert!(got.data["appearances"].is_array() && got.data["linked_from"].is_array());
    let doc = ws.execute("document.list", json!({})).data[0]["id"].clone();
    let rich = ws.execute("document.get", json!({"id": doc})).data["notes"].clone();
    assert!(ws.execute("item.update", json!({"id": first, "notes": rich})).ok);
    assert!(ws.execute("item.delete", json!({"id": first})).ok);
    assert!(!ws.execute("item.get", json!({"id": first})).ok);
    assert!(!ws.execute("item.delete", json!({"id": first})).ok);
}

#[test]
fn checkpoints_are_listed_newest_first() {
    let mut ws = Workspace::demo();
    let n = ws.execute("project.checkpoints", json!({})).data.as_array().unwrap().len();
    assert!(ws.execute("project.checkpoint", json!({"label": "Before the rewrite"})).ok);
    let list = ws.execute("project.checkpoints", json!({}));
    let rows = list.data.as_array().unwrap();
    assert_eq!(rows.len(), n + 1);
    assert_eq!(rows[0]["label"], "Before the rewrite");
}

#[test]
fn a_picture_is_stored_in_the_project_and_described() {
    let dir = std::env::temp_dir().join(format!("pm-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A 2x1 PNG.
    let png: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 2, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x72, 0xb6, 0x0d, 0x24, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60,
    ];
    let source = dir.join("dot.png");
    std::fs::write(&source, png).unwrap();
    let mut ws = Workspace::demo();
    let unsaved = ws.execute("image.add", json!({"path": source.display().to_string()}));
    assert!(!unsaved.ok, "an unsaved project has nowhere to keep the picture");
    assert!(ws.execute("project.save", json!({"path": dir.join("book.portmanteau").display().to_string()})).ok);
    let added = ws.execute("image.add", json!({"path": source.display().to_string(), "width": 100, "alt_text": " dot "}));
    assert!(added.ok, "{}", added.message);
    let image = &added.data["image"];
    assert!(image["asset_id"].as_str().unwrap().starts_with("images/img-"));
    assert_eq!(image["alt_text"], "dot");
    assert_eq!(image["width"].as_f64().unwrap().round(), 100.0);
    assert_eq!(image["height"].as_f64().unwrap().round(), 50.0);
    let text = dir.join("notes.txt");
    std::fs::write(&text, "not a picture").unwrap();
    let bad = ws.execute("image.add", json!({"path": text.display().to_string()}));
    assert!(!bad.ok);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn spelling_is_checked_suggested_and_remembered() {
    let mut ws = Workspace::demo();
    let reply = ws.execute("spell.check", json!({"text": "A garden gardn.\nCafé bad-wordz", "language": "en_CA"}));
    assert!(reply.ok, "{}", reply.message);
    let issues = reply.data["issues"].as_array().unwrap();
    assert_eq!(issues[0]["word"], "gardn");
    assert_eq!((issues[0]["paragraph"].as_u64(), issues[0]["start"].as_u64(), issues[0]["end"].as_u64()), (Some(0), Some(9), Some(14)));
    // Only the paragraphs asked for are checked.
    let second = ws.execute("spell.check", json!({"text": "A garden gardn.\nCafé wordzz", "paragraphs": [1]}));
    assert!(second.data["issues"].as_array().unwrap().iter().all(|i| i["paragraph"] == 1));
    let suggest = ws.execute("spell.suggest", json!({"word": "gardn"}));
    assert!(suggest.data["suggestions"].as_array().unwrap().iter().any(|s| s == "garden"));
    // A word added to the dictionary stops being flagged, and survives opening another project.
    assert!(ws.execute("spell.add", json!({"word": "Gardn"})).ok);
    assert!(ws.execute("project.new", json!({"title": "Other"})).ok);
    let again = ws.execute("spell.check", json!({"text": "gardn"}));
    assert_eq!(again.data["count"], 0);
    assert!(ws.execute("spell.language", json!({"language": "xx"})).ok == false);
    assert_eq!(ws.execute("spell.language", json!({"language": "fr_FR"})).data["language"], "fr_FR");
}

#[test]
fn export_layout_returns_pages_with_sources() {
    let mut ws = Workspace::demo();
    let all = ws.execute("export.layout", json!({"format": "PDF", "count": 3}));
    assert!(all.ok, "{}", all.message);
    assert!(all.data["width"].as_f64().unwrap() > 300.0);
    assert_eq!(all.data["pages"].as_array().unwrap().len(), 3);
    let docs = ws.execute("document.list", json!({}));
    let chapter = docs.data.as_array().unwrap().iter().find(|d| d["title"].as_str().unwrap_or("").starts_with("Chapter One")).unwrap()["id"].as_str().unwrap().to_string();
    let one = ws.execute("export.layout", json!({"document": chapter}));
    assert!(one.ok, "{}", one.message);
    let pages = one.data["pages"].as_array().unwrap();
    assert!(!pages.is_empty());
    assert!(pages.iter().flat_map(|p| p["items"].as_array().unwrap()).any(|i| i["source"]["doc"] == json!(chapter)));
    assert!(!ws.execute("export.layout", json!({"document": "nope"})).ok);
}

#[test]
fn a_new_project_can_start_with_front_and_back_matter_pages() {
    let mut ws = Workspace::demo();
    let reply = ws.execute(
        "project.new",
        json!({"title":"Fresh","kind":"Novel","starter_pages":[
            {"front":true,"title":"Copyright","text":"Copyright © [Year]","include":true},
            {"front":false,"title":"About the author","text":"[Author] is…","include":false}
        ]}),
    );
    assert!(reply.ok, "{}", reply.message);
    let titles: Vec<String> = ws.execute("document.list", json!({})).data.as_array().unwrap().iter().map(|d| d["title"].as_str().unwrap().to_string()).collect();
    assert!(titles.contains(&"Copyright".to_string()) && titles.contains(&"About the author".to_string()), "{titles:?}");
    let plain = ws.execute("project.new", json!({"title":"Plain","kind":"Novel"}));
    assert!(plain.ok);
    let titles: Vec<String> = ws.execute("document.list", json!({})).data.as_array().unwrap().iter().map(|d| d["title"].as_str().unwrap().to_string()).collect();
    assert!(!titles.contains(&"Copyright".to_string()), "no starter pages unless asked for");
}

#[test]
fn named_paragraph_styles_can_be_added_edited_and_removed() {
    let mut ws = Workspace::demo();
    let id = first_prose_id(&mut ws);
    let sheets = ws.execute("style.sheets", json!({}));
    assert!(sheets.ok && sheets.data.as_array().unwrap().iter().any(|s| s["id"] == "prose"));

    // Add, then change the look and what Enter moves to.
    let added = ws.execute("style.add", json!({"sheet": "prose", "name": "Epigraph"}));
    assert!(added.ok, "{}", added.message);
    let style = added.data["id"].as_str().unwrap().to_string();
    assert!(!ws.execute("style.add", json!({"sheet": "prose", "name": "Epigraph"})).ok, "names are unique");
    let edited = ws.execute("style.edit", json!({"sheet": "prose", "id": style, "format": {"italic": true, "indent": 36.0}, "next_style": "body"}));
    assert!(edited.ok, "{}", edited.message);
    let found = |ws: &mut Workspace| {
        let sheets = ws.execute("style.sheets", json!({})).data;
        sheets.as_array().unwrap().iter().find(|s| s["id"] == "prose").unwrap()["styles"]
            .as_array().unwrap().iter().find(|s| s["id"] == style.as_str()).cloned()
    };
    let now = found(&mut ws).unwrap();
    assert_eq!(now["format"]["italic"], true);
    assert_eq!(now["next_style"], "body");
    // The exports read it too, through the element styles.
    assert!(ws.project.styles.custom.iter().any(|c| c.name == "Epigraph" && c.style.italic));
    assert!(!ws.execute("style.edit", json!({"sheet": "prose", "id": style, "format": {"size": 900.0}})).ok);
    assert!(!ws.execute("style.edit", json!({"sheet": "prose", "id": style, "next_style": "no-such"})).ok);

    // A rename follows into the element styles; built-ins keep their names.
    assert!(ws.execute("style.edit", json!({"sheet": "prose", "id": style, "name": "Quotation"})).ok);
    assert!(ws.project.styles.custom.iter().any(|c| c.name == "Quotation"));
    assert!(!ws.execute("style.edit", json!({"sheet": "prose", "id": "body", "name": "Main"})).ok);
    // Editing a built-in reaches the project's element style.
    assert!(ws.execute("style.edit", json!({"sheet": "prose", "id": "body", "format": {"size": 13.0}})).ok);
    assert_eq!(ws.project.styles.body.size, 13.0);

    // A paragraph in the style falls back to the default when it is removed.
    let doc = ws.execute("document.get", json!({"id": id})).data;
    let mut content = doc["content"].clone();
    content["paragraphs"][0]["style_id"] = json!(style);
    assert!(ws.execute("document.update", json!({"id": id, "content": content})).ok);
    assert!(!ws.execute("style.remove", json!({"sheet": "prose", "id": "body"})).ok, "built-ins stay");
    assert!(ws.execute("style.remove", json!({"sheet": "prose", "id": style})).ok);
    assert!(found(&mut ws).is_none());
    let after = ws.execute("document.get", json!({"id": id})).data;
    assert_eq!(after["content"]["paragraphs"][0]["style_id"], "body");

    // Margins of a sheet.
    let m = ws.execute("style.sheet", json!({"sheet": "film-screenplay", "margins": {"left": 100.0}}));
    assert!(m.ok, "{}", m.message);
    assert_eq!(m.data["margins"]["left"], 100.0);
    assert!(!ws.execute("style.sheet", json!({"sheet": "film-screenplay", "margins": {"left": -5.0}})).ok);
}
