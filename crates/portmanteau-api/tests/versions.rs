//! Automatic versions and the commands around them, through the command API.

use portmanteau_api::Workspace;
use portmanteau_core::ProjectKind;
use serde_json::json;

#[test]
fn saving_text_takes_a_snapshot_and_history_commands_report_and_remove_it() {
    let mut ws = Workspace::new_project("T", ProjectKind::Novel);
    let id = ws.execute("document.create", json!({"title": "One"})).data["id"].as_str().unwrap().to_string();
    for text in ["first words", "more words"] {
        assert!(ws.execute("document.update", json!({"id": id, "text": text})).ok);
    }
    let list = ws.execute("project.snapshots", json!({})).data;
    assert_eq!(list.as_array().unwrap().len(), 1, "one a day");
    assert_eq!(list[0]["auto"], true);
    // A change that is not writing takes nothing.
    ws.execute("document.update", json!({"id": id, "title": "Renamed"}));
    assert_eq!(ws.execute("history.info", json!({})).data["snapshots"], 1);

    assert!(ws.execute("snapshot.delete", json!({"document_id": id, "id": list[0]["id"]})).ok);
    assert_eq!(ws.execute("history.info", json!({})).data["snapshots"], 0);
}

#[test]
fn rules_can_be_changed_and_switched_off_and_checkpoints_deleted() {
    let mut ws = Workspace::new_project("T", ProjectKind::Novel);
    let rules = ws.execute("history.rules", json!({"snapshots": {"days": 0}, "checkpoints": {"days": 1}})).data;
    assert_eq!((rules["snapshots"]["days"].as_u64(), rules["checkpoints"]["days"].as_u64()), (Some(0), Some(1)));
    assert!(!ws.execute("history.rules", json!({"snapshots": {"days": "often"}})).ok);

    let id = ws.execute("document.create", json!({"title": "One"})).data["id"].as_str().unwrap().to_string();
    ws.execute("document.update", json!({"id": id, "text": "words"}));
    assert!(ws.execute("project.snapshots", json!({})).data.as_array().unwrap().is_empty());
    let list = ws.execute("project.checkpoints", json!({})).data;
    assert_eq!(list[0]["auto"], true);
    assert!(ws.execute("checkpoint.delete", json!({"id": list[0]["id"]})).ok);
    assert!(ws.project.history.is_empty(), "nothing refers to the stored texts now");
}

#[test]
fn a_saved_project_brings_back_its_checkpoints() {
    let folder = std::env::temp_dir().join(format!("portmanteau-versions-{}.portmanteau", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut ws = Workspace::new_project("T", ProjectKind::Novel);
    let id = ws.execute("document.create", json!({"title": "One"})).data["id"].as_str().unwrap().to_string();
    ws.execute("document.update", json!({"id": id, "text": "before"}));
    let cp = ws.execute("project.checkpoint", json!({"label": "mine"})).data["id"].clone();
    ws.execute("document.update", json!({"id": id, "text": "after"}));
    assert!(ws.execute("project.save", json!({"path": folder.display().to_string()})).ok);

    let mut again = Workspace::open(&folder).unwrap();
    assert!(again.execute("project.restore_checkpoint", json!({"id": cp})).ok);
    assert_eq!(again.project.document(&id).unwrap().content.editor_text(), "before");
    std::fs::remove_dir_all(&folder).unwrap();
}
