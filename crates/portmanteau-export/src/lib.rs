//! Compilation and export.
//!
//! One manuscript model, many finish lines: print-ready PDF, reflowable EPUB,
//! editor-friendly DOCX, Final Draft FDX, Fountain, HTML, Markdown and
//! plain text — plus a project bundle for local archiving and backup.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use portmanteau_core::script;
use portmanteau_core::*;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

mod pdf;
pub use picture::{read_memory_picture, read_picture, set_memory_assets, LoadedPicture};
pub use pdf::{
    PdfImage,
    page_counts, pdf_layout, pdf_manuscript, pdf_page_count, PageCounts, PdfSource, text_width, Face, Family, PdfLayout,
    PdfLayoutSection, PdfPageLayout, PdfSegment, PdfText,
};

mod content;
mod picture;
mod util;
mod web;
pub use web::editor_css;
mod epub;
pub use epub::{ebook_preview, EbookPage, EbookPreview};
mod docx;
mod docx_comments;
mod layout;
mod script_title;
mod fdx;
mod fountain;
mod html;
mod markdown;
mod txt;
mod bundle;
use content::*;
use pdf::try_pdf_manuscript;
use picture::*;
use util::*;
use web::*;
use epub::*;
use docx::*;
use layout::*;
use script_title::*;
use fdx::*;
use fountain::*;
use html::*;
use markdown::*;
use txt::*;
use bundle::*;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportInfo {
    pub path: String,
    pub bytes: usize,
    pub words: u32,
    pub format: String,
    pub message: String,
    /// Every file written; more than one when compiling scripts separately.
    #[serde(default)]
    pub files: Vec<String>,
}

/// The project as compiled: every picture on a paragraph of its own (see
/// `RichDocument::separate_pictures`). Borrowed as it is when nothing needs it.
pub(crate) fn prepared(project: &Project) -> std::borrow::Cow<'_, Project> {
    let mixed = |doc: &Document| doc.content.paragraphs.iter().any(|p| p.has_mixed_picture());
    if !project.documents.iter().any(mixed) {
        return std::borrow::Cow::Borrowed(project);
    }
    let mut copy = project.clone();
    for doc in copy.documents.iter_mut() {
        doc.content.separate_pictures();
    }
    std::borrow::Cow::Owned(copy)
}

pub fn default_filename(project: &Project, kind: ExportKind) -> String {
    let base = slugify(&project.title);
    let base = if base.is_empty() { "manuscript" } else { base.as_str() };
    format!("{}.{}", base, kind.extension())
}

/// Compile the manuscript. One export is one kind of manuscript (see
/// `CompilePlan`); with `each_separately` a script compile writes one file per
/// script.
pub fn export(
    project: &Project,
    settings: &ExportSettings,
    output: Option<&Path>,
) -> Result<ExportInfo, String> {
    let settings = &*scoped(settings);
    let kinds = project.compile_kinds(settings);
    if kinds.len() > 1 && settings.kind != ExportKind::Bundle {
        return export_each_kind(project, settings, output, &kinds);
    }
    let plan = project.compile_plan(settings);
    let mut settings = settings.clone();
    settings.compile_type = Some(plan.kind);
    if plan.kind.is_script() {
        settings.include_toc = false;
        settings.include_chapter_numbers = false;
    }
    let settings = &settings;
    if settings.each_separately && plan.kind.is_script() {
        let groups = project.compile_groups(&plan);
        if !groups.is_empty() {
            let first = output_path(project, settings, output);
            let dir = first.parent().map(Path::to_path_buf).unwrap_or_default();
            let stem = first
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "manuscript".into());
            let (mut files, mut bytes, mut words) = (Vec::new(), 0usize, 0u32);
            let mut used: Vec<String> = Vec::new();
            for group in &groups {
                let mut each = settings.clone();
                each.scope = portmanteau_core::CompileScope::Documents(group.ids.clone());
                each.each_separately = false;
                let name = unique_group_name(&stem, &group.title, settings.kind.extension(), &mut used);
                let info = export_single(project, &each, Some(&dir.join(name)))?;
                bytes += info.bytes;
                words += info.words;
                files.extend(info.files);
            }
            return Ok(ExportInfo {
                path: dir.display().to_string(),
                bytes,
                words,
                format: settings.kind.label().to_string(),
                message: format!(
                    "{} exported · {} separate {} files",
                    settings.kind.label(),
                    files.len(),
                    plan.kind.label().to_lowercase()
                ),
                files,
            });
        }
    }
    export_single(project, settings, output)
}

/// A file name for one script of a separate compile: `stem-slug.ext`, with
/// `script` standing in for an empty slug and `-2`, `-3` … appended when two
/// scripts would otherwise share a name.
fn unique_group_name(stem: &str, title: &str, extension: &str, used: &mut Vec<String>) -> String {
    let slug = slugify(title);
    let slug = if slug.is_empty() { "script".to_owned() } else { slug };
    let mut name = format!("{stem}-{slug}.{extension}");
    let mut n = 2;
    while used.contains(&name) {
        name = format!("{stem}-{slug}-{n}.{extension}");
        n += 1;
    }
    used.push(name.clone());
    name
}

fn output_path(project: &Project, settings: &ExportSettings, output: Option<&Path>) -> PathBuf {
    match output {
        Some(p) => p.to_path_buf(),
        None => {
            let name = default_filename(project, settings.kind);
            if settings.output_path.trim().is_empty() {
                PathBuf::from("exports").join(name)
            } else {
                PathBuf::from(settings.output_path.trim()).join(name)
            }
        }
    }
}

/// Write a finished file. In the browser there is no disk: the file waits in
/// [`take_outbox`] for the page to offer it as a download.
#[cfg(not(target_arch = "wasm32"))]
fn write_output(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static OUTBOX: std::cell::RefCell<Vec<(String, Vec<u8>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
fn write_output(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "manuscript".into());
    OUTBOX.with(|outbox| outbox.borrow_mut().push((name, bytes.to_vec())));
    Ok(())
}

/// Files an export produced in the browser, as (file name, bytes), emptied by
/// the call.
#[cfg(target_arch = "wasm32")]
pub fn take_outbox() -> Vec<(String, Vec<u8>)> {
    OUTBOX.with(|outbox| std::mem::take(&mut *outbox.borrow_mut()))
}

/// A book's title page and Contents belong to a compile with the book in it.
fn scoped(settings: &ExportSettings) -> std::borrow::Cow<'_, ExportSettings> {
    use portmanteau_core::CompileScope;
    let (title_page, contents) = match settings.scope {
        CompileScope::FrontMatter => (true, false),
        CompileScope::BackMatter => (false, false),
        CompileScope::Research => (false, true),
        _ => return std::borrow::Cow::Borrowed(settings),
    };
    let mut copy = settings.clone();
    copy.include_title_page &= title_page;
    copy.include_toc &= contents;
    std::borrow::Cow::Owned(copy)
}

/// One file per manuscript type: the book under the usual name, each script
/// type with its name added.
fn export_each_kind(
    project: &Project,
    settings: &ExportSettings,
    output: Option<&Path>,
    kinds: &[CompileType],
) -> Result<ExportInfo, String> {
    let first = output_path(project, settings, output);
    let dir = first.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "manuscript".into());
    let (mut files, mut bytes, mut words) = (Vec::new(), 0usize, 0u32);
    for &kind in kinds {
        let mut each = settings.clone();
        each.compile_type = Some(kind);
        let name = if kind.is_script() {
            format!("{stem}-{}.{}", slugify(kind.label()), settings.kind.extension())
        } else {
            format!("{stem}.{}", settings.kind.extension())
        };
        let info = export(project, &each, Some(&dir.join(name)))?;
        bytes += info.bytes;
        words += info.words;
        files.extend(info.files);
    }
    Ok(ExportInfo {
        path: dir.display().to_string(),
        bytes,
        words,
        format: settings.kind.label().to_string(),
        message: format!("{} exported · {} files", settings.kind.label(), files.len()),
        files,
    })
}

fn export_single(
    project: &Project,
    settings: &ExportSettings,
    output: Option<&Path>,
) -> Result<ExportInfo, String> {
    let project = &*prepared(project);
    let path = output_path(project, settings, output);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not make folder: {e}"))?;
        }
    }

    let bytes: Vec<u8> = match settings.kind {
        ExportKind::Pdf => try_pdf_manuscript(project, settings)?,
        ExportKind::Epub => try_epub_manuscript(project, settings)?,
        ExportKind::Docx => try_docx_manuscript(project, settings)?,
        ExportKind::Fdx => fdx_manuscript(project, settings).into_bytes(),
        ExportKind::Fountain => fountain_manuscript(project, settings).into_bytes(),
        ExportKind::Html => html_manuscript(project, settings).into_bytes(),
        ExportKind::Markdown => markdown_manuscript(project, settings).into_bytes(),
        ExportKind::Txt => txt_manuscript(project, settings).into_bytes(),
        ExportKind::Bundle => bundle_manuscript(project, settings)?,
    };

    write_output(&path, &bytes)?;
    let plan = project.compile_plan(settings);
    let has_images = plan.included.iter().any(|doc| {
        rich_document_has_images(&doc.content)
            || (settings.include_synopsis && rich_document_has_images(&doc.synopsis))
            || (settings.include_notes && rich_document_has_images(&doc.notes))
    });
    // The PDF's own layout is the authority for the page count; the other
    // writers paginate in the reader or the word processor, so for them it is
    // an estimate from the same layout.
    let pages: u32 = pdf_page_count(project, settings) as u32;
    let page_word = if pages == 1 { "page" } else { "pages" };
    // These writers draw pictures that sit on a line of their own; a picture
    // that cannot be found or sits inside a line of text stays a placeholder.
    let draws_pictures = matches!(
        settings.kind,
        ExportKind::Pdf | ExportKind::Docx | ExportKind::Epub | ExportKind::Html
    );
    let message = if has_images && draws_pictures {
        format!(
            "{} exported · {pages} {page_word} estimated · Pictures are included; any that could not be found, or sit inside a line of text, appear as [Image] placeholders",
            settings.kind.label(),
        )
    } else if has_images {
        format!(
            "{} exported · {pages} {page_word} estimated · Images represented by alt-text placeholders; source assets are not embedded",
            settings.kind.label(),
        )
    } else {
        format!(
            "{} exported · {pages} {page_word} estimated",
            settings.kind.label()
        )
    };
    Ok(ExportInfo {
        path: path.display().to_string(),
        bytes: bytes.len(),
        words: plan.included.iter().map(|d| d.words()).sum(),
        format: settings.kind.label().to_string(),
        message,
        files: vec![path.display().to_string()],
    })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod style_audit;
