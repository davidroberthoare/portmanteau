//! Regressions found in review: workspace reset, Save As assets, id clashes,
//! argument checking and deletion.

use portmanteau_api::Workspace;
use serde_json::json;
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(portmanteau_core::new_id(tag))
}

#[test]
fn project_new_resets_the_whole_workspace() {
    let mut ws = Workspace::welcome();
    ws.path = Some(PathBuf::from("/nowhere/old.portmanteau"));
    ws.memory_assets.push(("assets/images/a.png".into(), vec![1]));
    let res = ws.execute("project.new", json!({"title": "Fresh", "kind": "Novel"}));
    assert!(res.ok);
    assert!(ws.path.is_none() && ws.memory_assets.is_empty() && ws.dirty);
    assert_eq!(ws.project.title, "Fresh");
}

#[test]
fn save_as_carries_the_assets_across() {
    let (a, b) = (scratch("sa-a"), scratch("sa-b"));
    let mut ws = Workspace::welcome();
    ws.save(Some(a.clone())).unwrap();
    std::fs::create_dir_all(a.join("assets/images")).unwrap();
    std::fs::write(a.join("assets/images/x.png"), b"png").unwrap();
    ws.save(Some(b.clone())).unwrap();
    assert!(b.join("assets/images/x.png").is_file());

    // A project held in memory writes its assets when first saved.
    let mut mem = Workspace::welcome();
    mem.memory_assets.push(("assets/images/m.png".into(), b"m".to_vec()));
    let c = scratch("sa-c");
    mem.save(Some(c.clone())).unwrap();
    assert!(c.join("assets/images/m.png").is_file());
    assert!(mem.memory_assets.is_empty());
    for d in [a, b, c] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn saving_never_fills_a_folder_that_is_not_a_project() {
    let dir = scratch("sa-foreign");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("thesis.docx"), b"x").unwrap();
    let mut ws = Workspace::welcome();
    let err = ws.save(Some(dir.clone())).unwrap_err();
    assert!(err.contains("not a Portmanteau project"), "{err}");
    assert!(dir.join("thesis.docx").is_file());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ids_sharing_a_prefix_keep_their_own_files() {
    let dir = scratch("sa-ids");
    let mut ws = Workspace::demo();
    let a = ws.execute("document.create", json!({"title": "Same", "text": "x"})).data["id"].as_str().unwrap().to_string();
    let b = ws.execute("document.create", json!({"title": "Same", "text": "x"})).data["id"].as_str().unwrap().to_string();
    for (id, new_id, text) in [(&a, "doc-clashing-one", "first body"), (&b, "doc-clashing-two", "second body")] {
        ws.project.document_mut(id).unwrap().id = new_id.into();
        ws.execute("document.update", json!({"id": new_id, "text": text}));
    }
    ws.save(Some(dir.clone())).unwrap();
    let back = Workspace::open(&dir).unwrap();
    let text = |id: &str| back.project.document(id).unwrap().content.plain_text();
    assert!(text("doc-clashing-one").contains("first body"));
    assert!(text("doc-clashing-two").contains("second body"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bad_arguments_are_errors_not_silent_defaults() {
    let mut ws = Workspace::demo();
    let id = ws.project.documents.iter().find(|d| !d.kind.is_folder()).unwrap().id.clone();
    assert!(!ws.execute("search.replace", json!({"query": "the", "replacement": "X", "field": "Text"})).ok);
    assert!(!ws.execute("search.replace", json!({"query": "the", "replacement": "X", "start": 3})).ok);
    assert!(!ws.execute("document.delete", json!({"id": "doc-missing"})).ok);
    assert!(!ws.execute("document.create", json!({"title": "t", "parent": "doc-missing"})).ok);
    assert!(!ws.execute("document.create", json!({"title": "t", "kind": "Nonsense"})).ok);
    assert!(!ws.execute("document.create", json!({"title": "t", "medium": "Nonsense"})).ok);
    assert!(!ws.execute("document.update", json!({"id": id, "medium": "Nonsense"})).ok);
    assert!(!ws.execute("item.add", json!({"title": "t", "kind": "Nonsense"})).ok);
    assert!(!ws.execute("research.add", json!({"title": "t", "parent": "doc-missing"})).ok);
    assert!(!ws.execute("export.preview", json!({"format": "Nonsense"})).ok);
    assert!(!ws.execute("export.settings.update", json!({"format": "PDF", "paper": "Nonsense"})).ok);
    // A manuscript document is not a research note.
    assert!(!ws.execute("research.update", json!({"id": id, "title": "x"})).ok);
}

#[test]
fn deleting_a_research_folder_removes_its_notes_files() {
    let dir = scratch("sa-research");
    let mut ws = Workspace::demo();
    ws.save(Some(dir.clone())).unwrap();
    let note = ws.execute("research.add", json!({"title": "n"})).data["id"].as_str().unwrap().to_string();
    let file = dir.join("attach.txt");
    std::fs::write(&file, b"hi").unwrap();
    assert!(ws.execute("research.attach", json!({"id": note, "path": file.display().to_string()})).ok);
    let stored = dir.join("assets/research").join(&note);
    assert!(stored.is_dir());
    // The Research folder itself is fixed; a folder inside it can go, with its notes.
    let research = ws.project.folder_id("Research").unwrap();
    let sub = ws.execute("document.create", json!({"parent": research, "title": "Sub", "kind": "Folder"})).data["id"].as_str().unwrap().to_string();
    assert!(ws.execute("document.move", json!({"id": note, "parent": sub})).ok);
    assert!(!ws.execute("document.delete", json!({"id": research})).ok, "fixed folder");
    assert!(ws.execute("document.delete", json!({"id": sub})).ok);
    assert!(!stored.exists());
    let _ = std::fs::remove_dir_all(dir);
}
