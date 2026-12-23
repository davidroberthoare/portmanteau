//! The outline, the corkboard and the story database as plain tables, for
//! printing and for spreadsheets (CSV).

use portmanteau_core::Project;
use serde_json::Value;

pub(crate) struct Report {
    pub(crate) columns: Vec<&'static str>,
    pub(crate) rows: Vec<Vec<String>>,
}

/// Build one report; `ids` limits it to those rows (what a filtered view shows).
pub(crate) fn build(project: &Project, name: &str, ids: Option<&[String]>) -> Option<Report> {
    let wanted = |id: &str| ids.is_none_or(|ids| ids.iter().any(|i| i == id));
    let yes_no = |b: bool| if b { "Yes" } else { "No" }.to_owned();
    if name == "database" {
        let rows = project
            .items
            .iter()
            .filter(|i| wanted(&i.id))
            .map(|i| vec![i.kind.label().to_owned(), i.title.clone(), i.tags.join(", "), i.notes.plain_text()])
            .collect();
        return Some(Report { columns: vec!["kind", "title", "tags", "notes"], rows });
    }
    let columns = match name {
        "outline" => vec!["part", "title", "kind", "label", "status", "words", "compile", "synopsis"],
        "corkboard" => vec!["part", "title", "label", "status", "words", "synopsis"],
        _ => return None,
    };
    let rows = project
        .ordered_documents()
        .into_iter()
        .filter(|d| !d.kind.is_folder() && project.special_root_title(d) == Some("Contents") && wanted(&d.id))
        .map(|d| {
            // The part is the folder the document sits in, unless that is Contents itself.
            let part = d
                .parent
                .as_deref()
                .and_then(|id| project.document(id))
                .filter(|p| p.parent.is_some())
                .map_or_else(String::new, |p| p.title.clone());
            columns
                .iter()
                .map(|&column| match column {
                    "part" => part.clone(),
                    "title" => d.title.clone(),
                    "kind" => d.kind.label().to_owned(),
                    "label" => d.label.clone(),
                    "status" => d.status.clone(),
                    "words" => d.words().to_string(),
                    "compile" => yes_no(d.include_in_export),
                    _ => d.synopsis.plain_text(),
                })
                .collect()
        })
        .collect();
    Some(Report { columns, rows })
}

/// A cell a spreadsheet would run as a formula gets an apostrophe in front, so
/// that text from someone else's copy stays text.
fn cell(text: &str) -> String {
    let formula = text.starts_with(['\t', '\r', '\n']) || text.trim_start().starts_with(['=', '+', '-', '@']);
    let mut safe = String::from(if formula { "'" } else { "" });
    // A spreadsheet set to split on semicolons or tabs ignores our quoting, so
    // what follows one of those, or a line break, can start a cell of its own.
    let mut at = 0;
    for piece in text.split_inclusive([';', '\t', '\r', '\n']) {
        let start = piece.trim_start_matches(|c: char| c.is_whitespace() || c == '"');
        // A dash there is usually a list; it is only guarded when it could call something.
        let runs = start.starts_with(['=', '+', '@']) || (start.starts_with('-') && text[at..].contains(['(', '|', '!']));
        if at > 0 && runs {
            safe.push('\'');
        }
        safe.push_str(piece);
        at += piece.len();
    }
    let text = safe;
    // Semicolons and tabs separate cells in some spreadsheets, so they are quoted too.
    if text.contains([',', ';', '\t', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// CSV with a header row. `headings` renames columns (the interface passes them translated).
pub(crate) fn csv(report: &Report, headings: Option<&Value>) -> String {
    let header: Vec<String> = report
        .columns
        .iter()
        .map(|c| cell(headings.and_then(|h| h.get(*c)).and_then(Value::as_str).unwrap_or(c)))
        .collect();
    let mut out = header.join(",") + "\r\n";
    for row in &report.rows {
        out += &(row.iter().map(|v| cell(v)).collect::<Vec<_>>().join(",") + "\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Workspace;
    use serde_json::json;

    #[test]
    fn reports_list_what_the_views_show_and_write_csv() {
        let mut ws = Workspace::demo();
        for name in ["outline", "corkboard", "database"] {
            let reply = ws.execute("report.get", json!({"report": name}));
            assert!(reply.ok, "{}", reply.message);
            assert!(!reply.data["rows"].as_array().unwrap().is_empty(), "{name}");
        }
        let none = ws.execute("report.get", json!({"report": "outline", "ids": []}));
        assert!(none.data["rows"].as_array().unwrap().is_empty());
        assert!(!ws.execute("report.get", json!({"report": "nothing"})).ok);

        let path = std::env::temp_dir().join(format!("portmanteau-report-{}.csv", std::process::id()));
        let reply = ws.execute("report.get", json!({"report": "database", "path": path, "headings": {"title": "Name"}}));
        assert!(reply.ok, "{}", reply.message);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("\u{feff}kind,Name,tags,notes\r\n"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn csv_cells_are_quoted_and_never_formulas() {
        assert_eq!(cell("a, \"b\""), "\"a, \"\"b\"\"\"");
        assert_eq!(cell("=1+1"), "'=1+1");
        assert_eq!(cell("-2"), "'-2");
        assert_eq!(cell("- a dash"), "'- a dash");
        assert_eq!(cell("  =1+1"), "'  =1+1");
        assert_eq!(cell("x;=1+1"), "\"x;'=1+1\"");
        assert_eq!(cell("x\t\"=1+1"), "\"x\t'\"\"=1+1\"");
        assert_eq!(cell("x\n-HYPERLINK(1)"), "\"x\n'-HYPERLINK(1)\"");
        assert_eq!(cell("To do:\n- pack"), "\"To do:\n- pack\"");
        // The call can sit past the next separator and still belong to the formula.
        assert_eq!(cell("x;-1+\tcmd|'/C calc'!A0;"), "\"x;'-1+\tcmd|'/C calc'!A0;\"");
        // Read the wrong way, split on semicolons and tabs, no piece is a formula.
        let row = [cell("a;=b"), cell("c\t@d; +e"), cell("=f")].join(",");
        for piece in row.split([';', '\t']) {
            assert!(!piece.trim_start_matches([' ', '"']).starts_with(['=', '+', '@']), "{piece}");
        }
    }
}
