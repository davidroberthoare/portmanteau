//! `Workspace::revision`: a counter a front end watches to know when to look
//! again (docs/tauri-migration.md §5.3).

use portmanteau_api::Workspace;
use serde_json::json;

fn first_document(ws: &mut Workspace) -> String {
    let list = ws.execute("document.list", json!({}));
    list.data
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["kind"] != "Folder")
        .map(|d| d["id"].as_str().unwrap().to_string())
        .unwrap()
}

#[test]
fn reading_leaves_the_revision_alone_and_changes_move_it() {
    let mut ws = Workspace::demo();
    let id = first_document(&mut ws);
    let start = ws.revision;

    ws.execute("document.get", json!({"id": id}));
    ws.execute("document.list", json!({}));
    ws.execute("search.find", json!({"query": "harbour"}));
    assert_eq!(ws.revision, start, "reads must not move the revision");

    ws.execute("document.update", json!({"id": id, "title": "Renamed"}));
    assert!(ws.revision > start);
    assert!(ws.dirty);

    let after_edit = ws.revision;
    ws.execute("project.update", json!({"author": "Someone Else"}));
    assert!(ws.revision > after_edit);
}

#[test]
fn a_failed_command_does_not_move_the_revision() {
    let mut ws = Workspace::demo();
    let start = ws.revision;
    let reply = ws.execute("document.update", json!({"id": "doc-missing", "title": "x"}));
    assert!(!reply.ok);
    assert_eq!(ws.revision, start);
}

#[test]
fn saving_and_replacing_the_project_keep_counting() {
    let mut ws = Workspace::demo();
    let folder = std::env::temp_dir().join(format!("pm-rev-{}.portmanteau", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    ws.execute("project.update", json!({"author": "A"}));
    let before_save = ws.revision;
    let saved = ws.execute("project.save", json!({"path": folder.to_string_lossy()}));
    assert!(saved.ok, "{}", saved.message);
    assert!(ws.revision > before_save, "the unsaved mark changed, so the revision moves");
    assert!(!ws.dirty);

    let before_open = ws.revision;
    let opened = ws.execute("project.open", json!({"path": folder.to_string_lossy()}));
    assert!(opened.ok, "{}", opened.message);
    assert!(ws.revision > before_open, "opening another project must not reset the counter");
    let _ = std::fs::remove_dir_all(&folder);
}
