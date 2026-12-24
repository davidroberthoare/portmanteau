//! TypeScript types for the Tauri app (docs/tauri-migration.md §5.2).
//!
//! `cargo test -p portmanteau-api --features ts --test ts_bindings` regenerates
//! the types into a temporary folder and fails if `tauri/src/api/types/` differs.
//! Run it with `UPDATE_TS_BINDINGS=1` to rewrite the committed files.
#![cfg(feature = "ts")]

use portmanteau_api::{ApiResponse, DocumentRow};
use portmanteau_core::{ReviewInfo, VersionRules};
use portmanteau_core::{DatabaseItem, Document, ElementStyle, ElementStyles, RichDocument, StyleSheet};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ts_rs::{Config, TS};

fn committed_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tauri/src/api/types")
}

fn read_dir(dir: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<String, String>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, files);
            } else if path.extension().is_some_and(|e| e == "ts") {
                let name = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                files.insert(name, fs::read_to_string(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(dir, dir, &mut files);
    files
}

#[test]
fn committed_typescript_types_are_current() {
    let scratch = std::env::temp_dir().join(format!("portmanteau-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    // Counters and sizes in the model are plain numbers in JSON, never bigints.
    let cfg = Config::new().with_large_int("number").with_out_dir(&scratch);
    ApiResponse::export_all(&cfg).unwrap();
    DocumentRow::export_all(&cfg).unwrap();
    ReviewInfo::export_all(&cfg).unwrap();
    Document::export_all(&cfg).unwrap();
    DatabaseItem::export_all(&cfg).unwrap();
    RichDocument::export_all(&cfg).unwrap();
    StyleSheet::export_all(&cfg).unwrap();
    ElementStyle::export_all(&cfg).unwrap();
    ElementStyles::export_all(&cfg).unwrap();
    VersionRules::export_all(&cfg).unwrap();
    let fresh = read_dir(&scratch);
    let _ = fs::remove_dir_all(&scratch);
    assert!(!fresh.is_empty(), "no types were generated");

    let committed = committed_dir();
    if std::env::var("UPDATE_TS_BINDINGS").is_ok() {
        let _ = fs::remove_dir_all(&committed);
        fs::create_dir_all(&committed).unwrap();
        for (name, text) in &fresh {
            let target = committed.join(name);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, text).unwrap();
        }
        return;
    }
    assert_eq!(
        fresh,
        read_dir(&committed),
        "tauri/src/api/types is stale: run UPDATE_TS_BINDINGS=1 cargo test -p portmanteau-api --features ts --test ts_bindings"
    );
}
