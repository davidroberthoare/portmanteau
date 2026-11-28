use super::*;

pub(crate) fn bundle_manuscript(project: &Project, settings: &ExportSettings) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut buf);
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let json = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
        let is_script = project.compile_plan(settings).kind.is_script();
        zip_add(&mut zip, "project.json", opts, json.as_bytes())?;
        zip_add(&mut zip, "manuscript.md", opts, markdown_manuscript(project, settings).as_bytes())?;
        if is_script {
            zip_add(&mut zip, "screenplay.fountain", opts, fountain_manuscript(project, settings).as_bytes())?;
        }
        let mut notes = String::new();
        for doc in &project.documents {
            if !doc.snapshots.is_empty() {
                notes.push_str(&format!(
                    "# {}\n\n{} snapshots\n\n",
                    doc.title,
                    doc.snapshots.len()
                ));
                for snap in &doc.snapshots {
                    notes.push_str(&format!("- {} · {} words · {}\n", snap.name, snap.words, snap.created));
                }
            }
        }
        zip_add(&mut zip, "version-notes.md", opts, notes.as_bytes())?;
        let contents = if is_script {
            "the project file, a Markdown manuscript, a Fountain screenplay, and version notes"
        } else {
            "the project file, a Markdown manuscript, and version notes"
        };
        let readme = format!(
            "{} by {}\n\nThis bundle contains {contents}.\nOpen project.json with Portmanteau to continue writing.\n",
            project.title, project.author
        );
        zip_add(&mut zip, "README.txt", opts, readme.as_bytes())?;
        zip.finish().map_err(|e| format!("Could not finish the bundle: {e}"))?;
    }
    Ok(buf)
}
