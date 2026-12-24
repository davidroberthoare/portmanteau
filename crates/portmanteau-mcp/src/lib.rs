#![recursion_limit = "512"]
//! MCP (Model Context Protocol) server for Portmanteau.
//!
//! The desktop API is exposed as MCP tools over newline-delimited JSON-RPC on
//! stdin/stdout. That makes the whole writing studio scriptable by an agent:
//! read the binder, write a chapter, snapshot it, export a screenplay.

use portmanteau_api::{ApiResponse, Workspace};
use serde_json::{json, Value};

pub fn tool_definitions() -> Value {
    let t = |name: &str, description: &str, schema: Value| {
        json!({"name": name, "description": description, "inputSchema": schema})
    };
    json!([
        t("project_info", "Summarise the open writing project: title, author, word count, document and version counts.", json!({"type":"object","properties":{}})),
        t("set_cover", "Set the book's cover picture (.png or .jpg), or clear it with an empty path. EPUB uses it unless that format has its own cover_image; give format to set or clear only that format's picture.", json!({"type":"object","properties":{"path":{"type":"string"},"format":{"type":"string"}},"required":["path"]})),
        t("update_project_details", "Change the project's own details. contact is free text, one line each (name, address, email, phone), printed bottom-left on a script's title page. draft_label is the draft's name (\"Draft\"); draft_date is printed as typed, and blank means the day of export.", json!({"type":"object","properties":{"title":{"type":"string"},"subtitle":{"type":"string"},"author":{"type":"string"},"genre":{"type":"string"},"logline":{"type":"string"},"contact":{"type":"string"},"draft_label":{"type":"string"},"draft_date":{"type":"string"},"goals":{"type":"object","description":"Writing goals: daily_words, weekly_words, daily_minutes, weekly_minutes (0 = none), show_meter, encouragement","properties":{"daily_words":{"type":"integer"},"weekly_words":{"type":"integer"},"daily_minutes":{"type":"integer"},"weekly_minutes":{"type":"integer"},"show_meter":{"type":"boolean"},"encouragement":{"type":"boolean"}}}}})),
        t("project_create", "Create a new project.", json!({"type":"object","properties":{"title":{"type":"string"},"kind":{"type":"string","enum":["Novel","Film","Television","Theatre","Mixed"]},"starter_pages":{"type":"array","description":"Pages for the Front and Back Matter folders","items":{"type":"object","properties":{"front":{"type":"boolean"},"title":{"type":"string"},"text":{"type":"string"},"include":{"type":"boolean"}}}}},"required":["title"]})),
        t("project_save", "Save the project to disk as a .portmanteau project folder.", json!({"type":"object","properties":{"path":{"type":"string"}}})),
        t("project_open", "Open a .portmanteau project folder.", json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})),
        t("project_pack", "Write the project and its attachments to one .zip file (a backup, or to send to someone).", json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})),
        t("project_open_zip", "Unpack a project .zip into a new folder and open it.", json!({"type":"object","properties":{"path":{"type":"string"},"folder":{"type":"string"}},"required":["path","folder"]})),
        t("list_binder", "List every document in the binder with parent, kind, medium, words, status and export flag.", json!({"type":"object","properties":{}})),
        t("read_document", "Read one document, including its text, script blocks, synopsis, notes and snapshots.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("create_document", "Create a document, chapter, scene or research note.", json!({"type":"object","properties":{"parent":{"type":"string"},"title":{"type":"string"},"kind":{"type":"string"},"medium":{"type":"string"}},"required":["title"]})),
        t("import_preview", "Read a Fountain, FDX, DOCX or plain-text file and report what importing it would do, without changing the project: the documents it would create (title, kind, words), the paragraph styles it uses with their default and current targets, the title-page details found, and warnings. Takes the same arguments as import_document.", json!({"type":"object","properties":{"path":{"type":"string"},"text":{"type":"string"},"format":{"type":"string","enum":["fountain","fdx","docx","text"]},"medium":{"type":"string"},"split":{"type":"boolean"},"style_map":{"type":"object","additionalProperties":{"type":"string"}}}})),
        t("import_document", "Import a Fountain, Final Draft (FDX), Word (DOCX) or plain-text file. A long file is split into several documents at its headings, sections or chapter lines. Returns the new document ids and warnings for anything that could not be carried across (images, footnotes, unknown paragraph types).", json!({"type":"object","properties":{"path":{"type":"string"},"text":{"type":"string"},"format":{"type":"string","enum":["fountain","fdx","docx","text"],"description":"Optional when path has a known extension."},"title":{"type":"string"},"parent":{"type":"string"},"medium":{"type":"string"},"split":{"type":"boolean","description":"false keeps the whole file as one document."},"style_map":{"type":"object","additionalProperties":{"type":"string"},"description":"Word and Final Draft only: source paragraph style name to what it becomes (heading:1, title, style:<id>, new:<Name> to add a new style of that name, auto, skip)."},"documents":{"type":"array","description":"Per-document choices from a preview, by index: {include, title, kind, parent}.","items":{"type":"object"}},"details":{"type":"object","description":"Exact title, author, contact and draft_date to set on the project (the review's choices).","additionalProperties":{"type":"string"}},"replace_details":{"type":"boolean","description":"A title page in the file fills the project's blank title, author, contact and draft date. true lets it replace values already set."}}})),
        t("update_document", "Update a document's title, prose text, synopsis, notes, status, label, export flag or whether its title prints (show_title).", json!({"type":"object","properties":{"id":{"type":"string"},"title":{"type":"string"},"text":{"type":"string"},"synopsis":{"type":"string"},"notes":{"type":"string"},"status":{"type":"string"},"label":{"type":"string"},"include_in_export":{"type":"boolean"},"show_title":{"type":"boolean"},"list_in_contents":{"type":"boolean","description":"List this document in the compiled Contents."},"medium":{"type":"string"},"word_target":{"type":"integer"}},"required":["id"]})),
        t("update_picture", "Change a picture in a document: size in points (width alone keeps the proportions), align left/center/right, wrap (text runs beside a left or right picture), padding around a wrapped picture, caption, description; `remove: true` deletes the picture. `paragraph` is the 0-based paragraph holding the picture.", json!({"type":"object","properties":{"id":{"type":"string"},"paragraph":{"type":"integer"},"remove":{"type":"boolean"},"width":{"type":"number"},"height":{"type":"number"},"align":{"type":"string","enum":["left","center","right"]},"wrap":{"type":"boolean"},"padding":{"type":"number"},"caption":{"type":"string"},"alt_text":{"type":"string"}},"required":["id","paragraph"]})),
        t("delete_document", "Delete a document and everything beneath it. The result lists what was removed, so restore_documents can bring it back.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("list_notes", "List a prose document's footnotes/endnotes (number, place, text).", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("add_note", "Add a footnote/endnote to a prose document at a character position (omitted = the end). It prints as an endnote at the end of its chapter.", json!({"type":"object","properties":{"id":{"type":"string"},"at":{"type":"integer"},"text":{"type":"string"}},"required":["id","text"]})),
        t("update_note", "Change the text of note number N (from 1, in reading order).", json!({"type":"object","properties":{"id":{"type":"string"},"number":{"type":"integer"},"text":{"type":"string"}},"required":["id","number","text"]})),
        t("remove_note", "Remove note number N from a document.", json!({"type":"object","properties":{"id":{"type":"string"},"number":{"type":"integer"}},"required":["id","number"]})),
        t("list_comments", "List a document's comments in reading order: author, text, replies, resolved, the passage and its character positions. Comments are never printed.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("add_comment", "Comment on a stretch of a document's text; start and end are character positions as search_project counts them.", json!({"type":"object","properties":{"id":{"type":"string"},"start":{"type":"integer"},"end":{"type":"integer"},"text":{"type":"string"}},"required":["id","start","end","text"]})),
        t("update_comment", "Change a comment's text, or resolve or reopen it.", json!({"type":"object","properties":{"id":{"type":"string"},"comment":{"type":"string"},"text":{"type":"string"},"resolved":{"type":"boolean"}},"required":["id","comment"]})),
        t("reply_to_comment", "Reply to a comment.", json!({"type":"object","properties":{"id":{"type":"string"},"comment":{"type":"string"},"text":{"type":"string"}},"required":["id","comment","text"]})),
        t("delete_comment", "Delete a comment; the text stays.", json!({"type":"object","properties":{"id":{"type":"string"},"comment":{"type":"string"}},"required":["id","comment"]})),
        t("create_review_copy", "Write a copy of chosen chapters (or, with whole, the whole project) to a .zip for someone else to comment on, or with can_edit to change. Chapters-only copies leave out notes, synopses, research, characters and history. A returning reader gets their own comment threads back; own_comments adds the writer's.", json!({"type":"object","properties":{"reader":{"type":"string"},"documents":{"type":"array","items":{"type":"string"}},"message":{"type":"string"},"can_edit":{"type":"boolean"},"whole":{"type":"boolean"},"own_comments":{"type":"boolean"},"attachments":{"type":"boolean","description":"With whole: include files attached to research notes (default true)"},"path":{"type":"string"}},"required":["reader","path"]})),
        t("return_review_comments", "In a copy someone sent: write the comments to a file to send back.", json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})),
        t("import_review_comments", "Add the comments from a file a reader sent back.", json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})),
        t("list_returned_changes", "List what a co-writer changed in the copy they sent back, without changing anything.", json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]})),
        t("apply_returned_changes", "Apply chosen changes (ids from list_returned_changes); the rest are turned down.", json!({"type":"object","properties":{"path":{"type":"string"},"accept":{"type":"array","items":{"type":"string"}},"revision":{"type":"integer"}},"required":["path","accept"]})),
        t("split_document", "Start a new document at a paragraph: everything from paragraph N on moves into a new document right after this one (titled with that paragraph's text unless title is given). The original is snapshotted first.", json!({"type":"object","properties":{"id":{"type":"string"},"paragraph":{"type":"integer"},"title":{"type":"string"}},"required":["id","paragraph"]})),
        t("merge_document", "Append a document to the one before it (same folder and medium) and remove it. The earlier document is snapshotted first; the removed document is returned.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("compare_checkpoint", "Compare a checkpoint with the project as it is now: which documents were added, removed or changed since, and with document the paragraph changes in one of them.", json!({"type":"object","properties":{"id":{"type":"string"},"document":{"type":"string"}},"required":["id"]})),
        t("restore_documents", "Put back documents that delete_document removed: pass its removed list. Attached research files are not restored.", json!({"type":"object","properties":{"documents":{"type":"array","items":{"type":"object"}}},"required":["documents"]})),
        t("move_document", "Reorder a document among its siblings (up/down), move it to the end of a folder (parent), or place it at an exact spot: parent + index (0 = first), or `before` a sibling id.", json!({"type":"object","properties":{"id":{"type":"string"},"direction":{"type":"string","enum":["up","down"]},"parent":{"type":["string","null"]},"index":{"type":"integer","description":"Position among the folder's other children, 0 = first."},"before":{"type":"string","description":"Place the document just before this sibling (in its folder, unless parent is given)."}},"required":["id"]})),
        t("snapshot_document", "Save a named version of a document before a risky edit.", json!({"type":"object","properties":{"id":{"type":"string"},"name":{"type":"string"},"note":{"type":"string"}},"required":["id","name"]})),
        t("list_snapshots", "List all document snapshots across the project.", json!({"type":"object","properties":{}})),
        t("restore_snapshot", "Restore a document to a saved snapshot.", json!({"type":"object","properties":{"document_id":{"type":"string"},"id":{"type":"string"}},"required":["document_id","id"]})),
        t("revert_changes", "Undo chosen changes from compare_snapshot (their numbers) so those paragraphs read as in the snapshot; other changes stay. The current text is snapshotted first.", json!({"type":"object","properties":{"document_id":{"type":"string"},"id":{"type":"string"},"changes":{"type":"array","items":{"type":"integer"}}},"required":["document_id","id","changes"]})),
        t("compare_snapshot", "Compare a saved document snapshot with the current text; returns paragraph-level changes, each run of changes numbered (hunk).", json!({"type":"object","properties":{"document_id":{"type":"string"},"id":{"type":"string"}},"required":["document_id","id"]})),
        t("checkpoint", "Save a full-project checkpoint before a milestone or export.", json!({"type":"object","properties":{"label":{"type":"string"}},"required":["label"]})),
        t("search_project", "Find text in the manuscript, front/back matter, research and database notes. Plain text by default; options for case, whole word and regular expressions; groups narrow it.", json!({"type":"object","properties":{"query":{"type":"string"},"case_sensitive":{"type":"boolean"},"whole_word":{"type":"boolean"},"regex":{"type":"boolean"},"groups":{"type":"array","items":{"type":"string","enum":["Manuscript","Matter","Research","Database"]}},"fields":{"type":"array","items":{"type":"string","enum":["Text","Synopsis","Notes"]},"description":"Which parts to search; omit for all."},"limit":{"type":"integer"}},"required":["query"]})),
        t("replace_text", "Replace matches of a search. Optionally limit to one document or item id. Each changed document is snapshotted first.", json!({"type":"object","properties":{"query":{"type":"string"},"replacement":{"type":"string"},"case_sensitive":{"type":"boolean"},"whole_word":{"type":"boolean"},"regex":{"type":"boolean"},"groups":{"type":"array","items":{"type":"string","enum":["Manuscript","Matter","Research","Database"]}},"fields":{"type":"array","items":{"type":"string","enum":["Text","Synopsis","Notes"]}},"id":{"type":"string"},"field":{"type":"string","enum":["Text","Synopsis","Notes"],"description":"With id: replace only in this field"},"start":{"type":"integer","description":"With id: the offset of one match (from search_project) to replace alone"}},"required":["query","replacement"]})),
        t("export_report", "The outline, corkboard or story database as a table and CSV text; with `path` the CSV file is written.", json!({"type":"object","properties":{"report":{"type":"string","enum":["outline","corkboard","database"]},"ids":{"type":"array","items":{"type":"string"}},"path":{"type":"string"}},"required":["report"]})),
        t("project_stats", "Word counts, page estimates, scenes, chapters and session history.", json!({"type":"object","properties":{}})),
        t("writing_activity", "How the writer has been working: time typing and reading, words added, edited and deleted by day, week, hour of day and document; goal progress, streaks and badges.", json!({"type":"object","properties":{}})),
        t("analyze_writing", "How the prose reads: sentence length, readability, dialogue share, -ly words, most-used words and echoed words. Give a document id, or leave it out for the whole manuscript.", json!({"type":"object","properties":{"id":{"type":"string"}}})),
        t("check_grammar", "Find grammar problems (and with style:true, style suggestions) in a document (id) or some text. English only. Each issue gives its paragraph, byte range within that paragraph, a message and replacement texts.", json!({"type":"object","properties":{"id":{"type":"string"},"text":{"type":"string"},"style":{"type":"boolean"},"language":{"type":"string","description":"en_US (default), en_GB, en_CA ..."}}})),
        t("parse_script", "Parse plain text into typed screenplay blocks and return Fountain.", json!({"type":"object","properties":{"text":{"type":"string"},"medium":{"type":"string"}},"required":["text"]})),
        t("compile_preview", "Preview what a compile would contain: included documents and skipped ones with the reason.", json!({"type":"object","properties":{"compile_type":{"type":"string","enum":["auto","prose","screenplay","tv","stage"],"description":"Which kind of manuscript to compile; auto follows the first included document."},"scope":{"type":"string","description":"everything (front matter, contents, back matter), contents, scripts, prose, front, back, research, or a document id (that item and everything beneath it)."},"each_separately":{"type":"boolean","description":"Script types: write one file per script."}}})),
        t("list_export_formats", "List supported output formats.", json!({"type":"object","properties":{}})),
        t("preview_ebook", "The EPUB's pages (XHTML in reading order), stylesheet and cover, without writing a file.", json!({"type":"object","properties":{}})),
        t("page_layout", "The compiled manuscript as laid-out pages (text lines with their source paragraph, pictures, page size); give `document` for one document's pages or `from`/`count` for a range.", json!({"type":"object","properties":{"format":{"type":"string"},"document":{"type":"string"},"from":{"type":"integer"},"count":{"type":"integer"},"compile_type":{"type":"string","enum":["auto","prose","screenplay","tv","stage"]},"scope":{"type":"string"}}})),
        t("export_manuscript", "Export the manuscript to PDF, EPUB, DOCX, FDX, Fountain, HTML, Markdown, text or a project bundle. Without a path the file goes into the project folder's exports folder; a relative path is inside the project folder.", json!({"type":"object","properties":{"compile_type":{"type":"string","enum":["auto","prose","screenplay","tv","stage"],"description":"Which kind of manuscript to compile; auto follows the first included document."},"scope":{"type":"string","description":"everything (front matter, contents, back matter), contents, scripts, prose, front, back, research, or a document id (that item and everything beneath it)."},"each_separately":{"type":"boolean","description":"Script types: write one file per script."},"format":{"type":"string"},"path":{"type":"string"},"paper":{"type":"string"},"include_toc":{"type":"boolean"},"toc_title":{"type":"string","description":"Heading above the table of contents (blank = Contents)."},"toc_after":{"type":["string","null"],"description":"Id of the front-matter document the table of contents follows; null = straight after the title page."},"toc_page_numbers":{"type":"boolean","description":"PDF: print each entry's page number."},"toc_leaders":{"type":"boolean","description":"PDF: dots between title and page number."},"toc_entries":{"type":"string","enum":["headings","titles","numbered"],"description":"How Contents entries read: as the chapter headings print, the chapter titles, or numbered titles."},"notes_at":{"type":"string","enum":["end","foot"],"description":"Where notes print: end of each chapter, or (PDF only) the foot of the page."},"include_title_page":{"type":"boolean"},"include_scene_numbers":{"type":"boolean"},"header_footer":{"type":"object","description":"Prose books: templates of six slots (left, centre, right in header and footer) with fields {page} {pages} {title} {author} {chapter} {chapter_number}. body.odd applies to all pages unless different_odd_even; front and back can be same, custom or none.","properties":{"page_numbers":{"type":"boolean"},"different_odd_even":{"type":"boolean"},"different_first_page":{"type":"boolean"},"no_header_on_chapter_openers":{"type":"boolean"},"restart_body_numbering":{"type":"boolean"},"number_format":{"type":"string","enum":["Arabic","RomanLower","RomanUpper"]},"start_number":{"type":"integer"},"header_spacing":{"type":"number"},"footer_spacing":{"type":"number"},"size":{"type":"number"},"body":{"type":"object","properties":{"odd":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"even":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"first":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}}}},"front":{"type":"object","properties":{"mode":{"type":"string","enum":["same","custom","none"]},"number_format":{"type":"string","enum":["Arabic","RomanLower","RomanUpper"]},"restart_numbering":{"type":"boolean"},"odd":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"even":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"first":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}}}},"back":{"type":"object","properties":{"mode":{"type":"string","enum":["same","custom","none"]},"number_format":{"type":"string","enum":["Arabic","RomanLower","RomanUpper"]},"restart_numbering":{"type":"boolean"},"odd":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"even":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"first":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}}}}}},"cover_image":{"type":"string","description":"This format's own cover picture; blank uses the project cover."},"include_cover":{"type":"boolean"},"font_size":{"type":"number"},"line_spacing":{"type":"number"}},"required":["format"]})),
        t("get_export_settings", "Read the compile settings for one output format.", json!({"type":"object","properties":{"format":{"type":"string"}},"required":["format"]})),
        t("update_export_settings", "Change the compile settings for one output format without touching the others.", json!({"type":"object","properties":{"compile_type":{"type":"string","enum":["auto","prose","screenplay","tv","stage"],"description":"Which kind of manuscript to compile; auto follows the first included document."},"scope":{"type":"string","description":"everything (front matter, contents, back matter), contents, scripts, prose, front, back, research, or a document id (that item and everything beneath it)."},"each_separately":{"type":"boolean","description":"Script types: write one file per script."},"format":{"type":"string"},"paper":{"type":"string","description":"US Letter, A4, A5, 5 × 8 in, 5.25 × 8 in, 5.5 × 8.5 in, 6 × 9 in, B-format (129 × 198 mm) or Custom size."},"paper_width_mm":{"type":"number","description":"With paper_height_mm: a custom page size in millimetres."},"paper_height_mm":{"type":"number"},"mirror_margins":{"type":"boolean","description":"Book margins: margins.left is the inside edge, margins.right the outside edge, swapped on left-hand pages (prose, PDF/DOCX/RTF)."},"chapters_start_right":{"type":"boolean","description":"Prose PDF: every chapter opens on a right-hand page, with a blank left-hand page where needed."},"font":{"type":"string"},"font_size":{"type":"number"},"line_spacing":{"type":"number"},"header_footer":{"type":"object","description":"Prose books: templates of six slots (left, centre, right in header and footer) with fields {page} {pages} {title} {author} {chapter} {chapter_number}. body.odd applies to all pages unless different_odd_even; front and back can be same, custom or none.","properties":{"page_numbers":{"type":"boolean"},"different_odd_even":{"type":"boolean"},"different_first_page":{"type":"boolean"},"no_header_on_chapter_openers":{"type":"boolean"},"restart_body_numbering":{"type":"boolean"},"number_format":{"type":"string","enum":["Arabic","RomanLower","RomanUpper"]},"start_number":{"type":"integer"},"header_spacing":{"type":"number"},"footer_spacing":{"type":"number"},"size":{"type":"number"},"body":{"type":"object","properties":{"odd":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"even":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"first":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}}}},"front":{"type":"object","properties":{"mode":{"type":"string","enum":["same","custom","none"]},"number_format":{"type":"string","enum":["Arabic","RomanLower","RomanUpper"]},"restart_numbering":{"type":"boolean"},"odd":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"even":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"first":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}}}},"back":{"type":"object","properties":{"mode":{"type":"string","enum":["same","custom","none"]},"number_format":{"type":"string","enum":["Arabic","RomanLower","RomanUpper"]},"restart_numbering":{"type":"boolean"},"odd":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"even":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}},"first":{"type":"object","properties":{"header":{"type":"array","items":{"type":"string"},"description":"Three texts: left, centre, right."},"footer":{"type":"array","items":{"type":"string"}}}}}}}},"cover_image":{"type":"string","description":"This format's own cover picture; blank uses the project cover."},"include_cover":{"type":"boolean"},"margins":{"description":"Page margins in points, e.g. {\"top\":72,\"left\":90}; omitted sides keep their value; \"auto\" returns to the automatic margins.","oneOf":[{"type":"string","enum":["auto"]},{"type":"object","properties":{"top":{"type":"number"},"bottom":{"type":"number"},"left":{"type":"number"},"right":{"type":"number"}}}]},"include_title_page":{"type":"boolean"},"include_toc":{"type":"boolean"},"toc_title":{"type":"string","description":"Heading above the table of contents (blank = Contents)."},"toc_after":{"type":["string","null"],"description":"Id of the front-matter document the table of contents follows; null = straight after the title page."},"toc_page_numbers":{"type":"boolean","description":"PDF: print each entry's page number."},"toc_leaders":{"type":"boolean","description":"PDF: dots between title and page number."},"toc_entries":{"type":"string","enum":["headings","titles","numbered"],"description":"How Contents entries read: as the chapter headings print, the chapter titles, or numbered titles."},"include_chapter_numbers":{"type":"boolean"},"include_scene_numbers":{"type":"boolean"}},"required":["format"]})),
        t("reset_export_settings", "Drop one output format's own compile settings so it is seeded again from the project's base styles.", json!({"type":"object","properties":{"format":{"type":"string"}},"required":["format"]})),
        t("get_project_style", "Read the project's per-element styles (font, size, leading, indent, spacing).", json!({"type":"object","properties":{}})),
        t("update_project_style", "Change per-element styles, which seed new output formats. Send nested objects, one per element: {\"body\":{\"size\":12,\"font\":\"Georgia\",\"align\":\"Justify\",\"first_line_indent\":18},\"dialogue\":{\"indent\":80}}. align is Left, Center, Right or Justify; indents and spacing are points. border_top/right/bottom/left rule those sides, border_width and border_padding are points, drop_cap sets the first letter large (prose).", json!({"type":"object","additionalProperties":{"type":"object","properties":{"font":{"type":"string"},"size":{"type":"number"},"leading":{"type":"number"},"indent":{"type":"number"},"first_line_indent":{"type":"number"},"right_indent":{"type":"number"},"before":{"type":"number"},"after":{"type":"number"},"align":{"type":"string","enum":["Left","Center","Right","Justify"]},"border_top":{"type":"boolean"},"border_right":{"type":"boolean"},"border_bottom":{"type":"boolean"},"border_left":{"type":"boolean"},"border_width":{"type":"number"},"border_padding":{"type":"number"},"drop_cap":{"type":"boolean"}}}})),
        t("list_style_sheets", "List the project's style sheets: for each writing mode its page margins and named paragraph styles.", json!({"type":"object","properties":{}})),
        t("update_style_sheet", "Change the page margins of a style sheet.", json!({"type":"object","properties":{"sheet":{"type":"string"},"margins":{"type":"object"}},"required":["sheet","margins"]})),
        t("add_paragraph_style", "Add a named paragraph style to a style sheet.", json!({"type":"object","properties":{"sheet":{"type":"string"},"name":{"type":"string"}},"required":["sheet","name"]})),
        t("edit_paragraph_style", "Change a named paragraph style: its look (format: font, size, leading, indents, before, after, align, flags, border_top/right/bottom/left, border_width, border_padding, drop_cap), next_style (what Enter moves to; null repeats) or, for a style you added, its name.", json!({"type":"object","properties":{"sheet":{"type":"string"},"id":{"type":"string"},"name":{"type":"string"},"format":{"type":"object"},"next_style":{"type":["string","null"]}},"required":["sheet","id"]})),
        t("remove_paragraph_style", "Remove a style you added; paragraphs that used it fall back to the sheet's default.", json!({"type":"object","properties":{"sheet":{"type":"string"},"id":{"type":"string"}},"required":["sheet","id"]})),
        t("add_item", "Add a story-database item: a character, place, event, prop or custom record.", json!({"type":"object","properties":{"kind":{"type":"string","enum":["Character","Place","Event","Prop","Custom"]},"title":{"type":"string"},"notes":{"type":"string"},"tags":{"type":"array","items":{"type":"string"}}},"required":["title"]})),
        t("add_research_note", "Add a research note and its binder entry.", json!({"type":"object","properties":{"title":{"type":"string"},"body":{"type":"string"},"kind":{"type":"string"},"source":{"type":"string"}},"required":["title"]})),
        t("list_research", "List research notes with their kind, source, word count and attachments.", json!({"type":"object","properties":{}})),
        t("update_research_note", "Change a research note: title, body, kind (Note, Interview, Data, Archive, Image, Place) or source.", json!({"type":"object","properties":{"id":{"type":"string"},"title":{"type":"string"},"body":{"type":"string"},"kind":{"type":"string"},"source":{"type":"string"}},"required":["id"]})),
        t("attach_research_file", "Copy a file into a research note's attachments. The project must have been saved.", json!({"type":"object","properties":{"id":{"type":"string"},"path":{"type":"string"}},"required":["id","path"]})),
        t("restore_checkpoint", "Restore the whole project to a saved checkpoint (the checkpoint list is kept).", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("characters_from_script", "Add database characters for the names in script character cues that have no entry yet. With preview true, only list the names and how often each speaks.", json!({"type":"object","properties":{"preview":{"type":"boolean"},"documents":{"type":"array","items":{"type":"string"},"description":"Only these script document ids."}}})),
        t("store_image", "Copy a PNG or JPEG into the saved project and return the picture object to place in a document's content (update_document).", json!({"type":"object","properties":{"path":{"type":"string"},"standalone":{"type":"boolean"},"width":{"type":"number"},"alt_text":{"type":"string"},"caption":{"type":"string"}},"required":["path"]})),
        t("check_spelling", "Misspelled words in a document (id) or some text, as byte ranges within each paragraph's text; `paragraphs` limits it to those paragraph numbers.", json!({"type":"object","properties":{"id":{"type":"string"},"text":{"type":"string"},"language":{"type":"string"},"paragraphs":{"type":"array","items":{"type":"integer"}}}})),
        t("suggest_spelling", "Suggested spellings for a misspelled word.", json!({"type":"object","properties":{"word":{"type":"string"},"limit":{"type":"integer"},"language":{"type":"string"}},"required":["word"]})),
        t("add_to_dictionary", "Add a word to the personal dictionary.", json!({"type":"object","properties":{"word":{"type":"string"}},"required":["word"]})),
        t("list_items", "List the story-database items (characters, places, events, props) with their notes and tags, optionally only one kind.", json!({"type":"object","properties":{"kind":{"type":"string","enum":["Character","Place","Event","Prop","Custom"]}}})),
        t("update_item", "Change a story-database item: kind, title, notes, tags or colour.", json!({"type":"object","properties":{"id":{"type":"string"},"kind":{"type":"string","enum":["Character","Place","Event","Prop","Custom"]},"title":{"type":"string"},"notes":{"type":"string"},"tags":{"type":"array","items":{"type":"string"}},"color":{"type":"integer"}},"required":["id"]})),
        t("delete_snapshot", "Delete one snapshot of a document.", json!({"type":"object","properties":{"document_id":{"type":"string"},"id":{"type":"string"}},"required":["document_id","id"]})),
        t("delete_checkpoint", "Delete one checkpoint.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("version_rules", "Read or change when automatic snapshots and checkpoints are taken (words changed, hours, writing days; 0 = off).", json!({"type":"object","properties":{"snapshots":{"type":"object"},"checkpoints":{"type":"object"},"limit_mb":{"type":"integer"}}})),
        t("history_info", "How many snapshots and checkpoints the project holds and how big they are.", json!({"type":"object","properties":{}})),
        t("tidy_history", "Thin old automatic versions harder; never the writer's own. preview only counts.", json!({"type":"object","properties":{"preview":{"type":"boolean"}}})),
        t("list_checkpoints", "List the project's version checkpoints, newest first.", json!({"type":"object","properties":{}})),
        t("get_item", "Read one story-database item, where it appears in the writing and which items link to it.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("delete_item", "Delete a story-database item.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("delete_research_note", "Delete a research note and its attached files.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]})),
        t("detach_research_file", "Remove one attached file from a research note.", json!({"type":"object","properties":{"id":{"type":"string"},"name":{"type":"string"}},"required":["id","name"]})),
        t("list_commands", "List every raw API command (for building new clients).", json!({"type":"object","properties":{}}))
    ])
}

pub fn call_tool(ws: &mut Workspace, name: &str, args: &Value) -> ApiResponse {
    let (command, mut payload) = match name {
        "project_info" => ("project.info", json!({})),
        "update_project_details" => ("project.update", args.clone()),
        "set_cover" => ("project.set_cover", args.clone()),
        "project_create" => ("project.new", args.clone()),
        "project_save" => ("project.save", args.clone()),
        "project_open" => ("project.open", args.clone()),
        "project_pack" => ("project.pack", args.clone()),
        "project_open_zip" => ("project.open_zip", args.clone()),
        "list_binder" => ("document.list", json!({})),
        "read_document" => ("document.get", args.clone()),
        "create_document" => ("document.create", args.clone()),
        "import_preview" => ("document.import_preview", args.clone()),
        "import_document" => ("document.import", args.clone()),
        "update_document" => ("document.update", args.clone()),
        "update_picture" => ("document.picture", args.clone()),
        "delete_document" => ("document.delete", args.clone()),
        "restore_documents" => ("document.restore", args.clone()),
        "compare_checkpoint" => ("checkpoint.diff", args.clone()),
        "delete_snapshot" => ("snapshot.delete", args.clone()),
        "delete_checkpoint" => ("checkpoint.delete", args.clone()),
        "version_rules" => ("history.rules", args.clone()),
        "history_info" => ("history.info", args.clone()),
        "tidy_history" => ("history.tidy", args.clone()),
        "list_comments" => ("comment.list", args.clone()),
        "add_comment" => ("comment.add", args.clone()),
        "update_comment" => ("comment.update", args.clone()),
        "reply_to_comment" => ("comment.reply", args.clone()),
        "delete_comment" => ("comment.delete", args.clone()),
        "create_review_copy" => ("review.create", args.clone()),
        "return_review_comments" => ("review.return", args.clone()),
        "import_review_comments" => ("review.import", args.clone()),
        "list_returned_changes" => ("review.changes", args.clone()),
        "apply_returned_changes" => ("review.apply", args.clone()),
        "split_document" => ("document.split", args.clone()),
        "merge_document" => ("document.merge", args.clone()),
        "list_notes" => ("note.list", args.clone()),
        "add_note" => ("note.add", args.clone()),
        "update_note" => ("note.update", args.clone()),
        "remove_note" => ("note.remove", args.clone()),
        "move_document" => ("document.move", args.clone()),
        "snapshot_document" => ("document.snapshot", args.clone()),
        "list_snapshots" => ("project.snapshots", json!({})),
        "restore_snapshot" => ("snapshot.restore", args.clone()),
        "compare_snapshot" => ("snapshot.diff", args.clone()),
        "revert_changes" => ("snapshot.revert", args.clone()),
        "checkpoint" => ("project.checkpoint", args.clone()),
        "search_project" => ("search.find", args.clone()),
        "replace_text" => ("search.replace", args.clone()),
        "export_report" => ("report.get", args.clone()),
        "project_stats" => ("stats", json!({})),
        "writing_activity" => ("stats.activity", json!({})),
        "analyze_writing" => ("stats.analysis", args.clone()),
        "check_grammar" => ("grammar.check", args.clone()),
        "parse_script" => ("script.parse", args.clone()),
        "compile_preview" => ("export.preview", args.clone()),
        "list_export_formats" => ("export.formats", json!({})),
        "export_manuscript" => ("export.run", args.clone()),
        "preview_ebook" => ("export.ebook", json!({})),
        "page_layout" => ("export.layout", args.clone()),
        "get_export_settings" => ("export.settings.get", args.clone()),
        "update_export_settings" => ("export.settings.update", args.clone()),
        "reset_export_settings" => ("export.settings.reset", args.clone()),
        "get_project_style" => ("style.get", json!({})),
        "update_project_style" => ("style.update", args.clone()),
        "list_style_sheets" => ("style.sheets", json!({})),
        "update_style_sheet" => ("style.sheet", args.clone()),
        "add_paragraph_style" => ("style.add", args.clone()),
        "edit_paragraph_style" => ("style.edit", args.clone()),
        "remove_paragraph_style" => ("style.remove", args.clone()),
        "add_item" => ("item.add", args.clone()),
        "add_research_note" => ("research.add", args.clone()),
        "list_research" => ("research.list", json!({})),
        "update_research_note" => ("research.update", args.clone()),
        "attach_research_file" => ("research.attach", args.clone()),
        "restore_checkpoint" => ("project.restore_checkpoint", args.clone()),
        "characters_from_script" => ("item.from_cues", args.clone()),
        "store_image" => ("image.add", args.clone()),
        "check_spelling" => ("spell.check", args.clone()),
        "suggest_spelling" => ("spell.suggest", args.clone()),
        "add_to_dictionary" => ("spell.add", args.clone()),
        "list_items" => ("item.list", args.clone()),
        "update_item" => ("item.update", args.clone()),
        "list_checkpoints" => ("project.checkpoints", json!({})),
        "get_item" => ("item.get", args.clone()),
        "delete_item" => ("item.delete", args.clone()),
        "delete_research_note" => ("research.delete", args.clone()),
        "detach_research_file" => ("research.detach", args.clone()),
        "list_commands" => ("commands", json!({})),
        other => {
            return ApiResponse {
                ok: false,
                command: other.into(),
                message: format!("Unknown MCP tool: {other}"),
                data: Value::Null,
            }
        }
    };
    if payload.is_null() {
        payload = json!({});
    }
    ws.execute(command, payload)
}

/// Handle one JSON-RPC message. Returns `None` for notifications.
pub fn handle_message(ws: &mut Workspace, message: &Value) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = message.get("params").cloned().unwrap_or(json!({}));
    let id = id?;
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "portmanteau", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "Portmanteau is a writing studio for novels, film, TV and theatre. Read the project, write documents, snapshot versions and compile to professional formats."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tool_definitions()})),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let res = call_tool(ws, name, &args);
            if res.ok {
                Ok(json!({
                    "content": [{"type": "text", "text": serde_json::to_string_pretty(&res.data).unwrap_or_default()}],
                    "structuredContent": {"ok": true, "message": res.message, "data": res.data},
                    "isError": false
                }))
            } else {
                Ok(json!({
                    "content": [{"type": "text", "text": res.message}],
                    "isError": true
                }))
            }
        }
        "resources/list" => Ok(json!({"resources": [
            {"uri": "portmanteau://project", "name": "Open project", "description": "Project summary", "mimeType": "application/json"},
            {"uri": "portmanteau://binder", "name": "Binder", "description": "Every document in the project", "mimeType": "application/json"}
        ]})),
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            let res = match uri {
                "portmanteau://project" => ws.execute("project.info", json!({})),
                "portmanteau://binder" => ws.execute("document.list", json!({})),
                _ => ApiResponse {
                    ok: false,
                    command: "resources/read".into(),
                    message: "Unknown resource".into(),
                    data: Value::Null,
                },
            };
            if res.ok {
                Ok(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": serde_json::to_string_pretty(&res.data).unwrap_or_default()}]}))
            } else {
                Err((-32602, res.message))
            }
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };
    Some(match result {
        Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
        Err((code, message)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
    })
}

pub fn serve_stdio() {
    use std::io::{BufRead, Write};
    let path = std::env::args()
        .position(|a| a == "--project")
        .and_then(|i| std::env::args().nth(i + 1));
    let mut ws = match path {
        Some(p) => Workspace::open(std::path::Path::new(&p)).unwrap_or_else(|e| {
            eprintln!("portmanteau-mcp: {e}; starting the demonstration project");
            Workspace::demo()
        }),
        None => Workspace::demo(),
    };
    eprintln!("portmanteau-mcp {} ready on stdio", env!("CARGO_PKG_VERSION"));
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let message: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("Parse error: {e}")}});
                println!("{err}");
                let _ = std::io::stdout().flush();
                continue;
            }
        };
        if let Some(response) = handle_message(&mut ws, &message) {
            println!("{response}");
            let _ = std::io::stdout().flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_handshake() {
        let mut ws = Workspace::demo();
        let res = handle_message(
            &mut ws,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        )
        .unwrap();
        assert_eq!(res["result"]["serverInfo"]["name"], "portmanteau");
    }

    #[test]
    fn tools_list_is_non_empty() {
        let mut ws = Workspace::demo();
        let res = handle_message(
            &mut ws,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        )
        .unwrap();
        assert!(res["result"]["tools"].as_array().unwrap().len() > 10);
    }

    #[test]
    fn call_reads_binder() {
        let mut ws = Workspace::demo();
        let res = handle_message(
            &mut ws,
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"project_info","arguments":{}}}),
        )
        .unwrap();
        assert_eq!(res["result"]["isError"], false);
    }

    #[test]
    fn every_listed_tool_is_wired_to_a_command() {
        let mut ws = Workspace::demo();
        for tool in tool_definitions().as_array().unwrap() {
            let name = tool["name"].as_str().unwrap();
            if matches!(name, "project_save" | "export_manuscript") {
                continue; // these write files even with an empty payload
            }
            let res = call_tool(&mut ws, name, &json!({}));
            assert!(!res.message.starts_with("Unknown MCP tool"), "{name} is listed but not wired");
        }
    }
}
