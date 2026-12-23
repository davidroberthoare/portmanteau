use super::*;

/// A bundled face carried inside the EPUB. The reader may ignore the CSS
/// family when the writer chooses their own, but every fallback in the stack
/// then resolves to the same Liberation face the editor draws with.
pub(crate) struct EpubFont {
    file: &'static str,
    family: &'static str,
    style: &'static str,
    weight: &'static str,
    bytes: &'static [u8],
}

pub(crate) const EPUB_FONTS: [EpubFont; 9] = [
    EpubFont {
        file: "LiberationSerif-Regular.ttf",
        family: "Liberation Serif",
        style: "normal",
        weight: "normal",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationSerif-Regular.ttf"
        )),
    },
    EpubFont {
        file: "LiberationSerif-Bold.ttf",
        family: "Liberation Serif",
        style: "normal",
        weight: "bold",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationSerif-Bold.ttf"
        )),
    },
    EpubFont {
        file: "LiberationSerif-Italic.ttf",
        family: "Liberation Serif",
        style: "italic",
        weight: "normal",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationSerif-Italic.ttf"
        )),
    },
    EpubFont {
        file: "LiberationSans-Regular.ttf",
        family: "Liberation Sans",
        style: "normal",
        weight: "normal",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationSans-Regular.ttf"
        )),
    },
    EpubFont {
        file: "LiberationSans-Bold.ttf",
        family: "Liberation Sans",
        style: "normal",
        weight: "bold",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationSans-Bold.ttf"
        )),
    },
    EpubFont {
        file: "LiberationSans-Italic.ttf",
        family: "Liberation Sans",
        style: "italic",
        weight: "normal",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationSans-Italic.ttf"
        )),
    },
    EpubFont {
        file: "LiberationMono-Regular.ttf",
        family: "Liberation Mono",
        style: "normal",
        weight: "normal",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationMono-Regular.ttf"
        )),
    },
    EpubFont {
        file: "LiberationMono-Bold.ttf",
        family: "Liberation Mono",
        style: "normal",
        weight: "bold",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationMono-Bold.ttf"
        )),
    },
    EpubFont {
        file: "LiberationMono-Italic.ttf",
        family: "Liberation Mono",
        style: "italic",
        weight: "normal",
        bytes: include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/LiberationMono-Italic.ttf"
        )),
    },
];

/// `@font-face` rules for the embedded faces only.
fn font_face_css(fonts: &[&EpubFont]) -> String {
    fonts
        .iter()
        .map(|font| {
            format!(
                "@font-face {{ font-family: \"{}\"; src: url(\"fonts/{}\") format(\"truetype\"); font-style: {}; font-weight: {}; }}\n",
                font.family, font.file, font.style, font.weight
            )
        })
        .collect()
}

fn epub_font_id(file: &str) -> String {
    format!("font-{}", file.trim_end_matches(".ttf"))
}

/// Faces worth shipping: every face of each family the stylesheet names. A
/// book set in serif carries the three serif faces, not all nine.
fn used_fonts(css: &str) -> Vec<&'static EpubFont> {
    EPUB_FONTS
        .iter()
        .filter(|font| css.contains(&format!("\"{}\"", font.family)))
        .collect()
}

/// Resolve an optional EPUB cover: this format's own picture if it names one,
/// else the project's. A missing or unreadable file is not an export error:
/// the book is still valid without its cover.
pub(crate) fn cover_image(
    project: &Project,
    settings: &ExportSettings,
) -> Option<(String, &'static str, Vec<u8>)> {
    if !settings.include_cover {
        return None;
    }
    let own = settings.cover_image.trim();
    let raw = if own.is_empty() { project.cover_image.trim() } else { own };
    if raw.is_empty() {
        return None;
    }
    // A project with no folder (the browser version) keeps its cover in memory.
    if settings.asset_root.is_none() {
        if let Some(bytes) = crate::picture::memory_asset(raw) {
            let bytes = (*bytes).clone();
            let ext = raw.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let (media, ext) = match ext.as_str() {
                "jpg" | "jpeg" => ("image/jpeg", "jpg"),
                "png" => ("image/png", "png"),
                _ => return None,
            };
            let looks_right = if media == "image/png" { bytes.starts_with(&[0x89, b'P', b'N', b'G']) } else { bytes.starts_with(&[0xFF, 0xD8]) };
            return looks_right.then_some((ext.to_string(), media, bytes));
        }
    }
    let mut path = std::path::PathBuf::from(raw);
    if let Some(root) = &settings.asset_root {
        // In a saved project, every cover (the project's or this format's) is a
        // copy under `assets/`. A path read from a project file must stay inside
        // that folder: no absolute paths, no `..`, nothing a symlink leads out of.
        if !path.is_relative()
            || path.components().any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return None;
        }
        let real_assets = fs::canonicalize(root.join("assets")).ok()?;
        let real = fs::canonicalize(root.join(&path)).ok()?;
        if !real.starts_with(&real_assets) {
            return None;
        }
        path = real;
    }
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let media = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        _ => return None,
    };
    const MAX_COVER_BYTES: u64 = 30 * 1024 * 1024;
    if fs::metadata(&path).ok()?.len() > MAX_COVER_BYTES {
        return None;
    }
    let bytes = fs::read(&path).ok()?;
    // The file must really be the picture its extension claims.
    let looks_right = match media {
        "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        _ => bytes.starts_with(&[0xFF, 0xD8]),
    };
    if !looks_right {
        return None;
    }
    Some((ext, media, bytes))
}


// ---------------------------------------------------------------------------
// Package assembly
// ---------------------------------------------------------------------------

/// One XHTML page of the book.
struct Page {
    file: String,
    title: String,
    body: String,
    /// Listed in the reader's table of contents.
    in_nav: bool,
}

const XHTML_NS: &str = "http://www.w3.org/1999/xhtml";

fn xhtml_document(title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"{XHTML_NS}\" xmlns:epub=\"http://www.idpf.org/2007/ops\" xml:lang=\"en\">\n\
         <head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\n\
         <body>\n{body}</body>\n</html>\n",
        xml_escape(title),
    )
}

const CONTAINER_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n\
  <rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles>\n\
</container>";

/// The visible Contents page and its reader-menu twin share the same list.
fn contents_list(pages: &[Page]) -> String {
    pages
        .iter()
        .filter(|page| page.in_nav)
        .map(|page| format!("<li><a href=\"{}\">{}</a></li>\n", page.file, xml_escape(&page.title)))
        .collect()
}

fn nav_document(pages: &[Page], heading: &str) -> String {
    // A navigation list may not be empty (stores reject the book). When no
    // chapter made it in (nothing to compile), point at the first page.
    let mut list = contents_list(pages);
    if list.is_empty() {
        if let Some(first) = pages.first() {
            list = format!("<li><a href=\"{}\">{}</a></li>\n", first.file, xml_escape(&first.title));
        }
    }
    let heading = xml_escape(heading);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
         <html xmlns=\"{XHTML_NS}\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n\
         <head><title>{heading}</title></head><body>\n\
         <nav epub:type=\"toc\" id=\"toc\"><h1>{heading}</h1><ol>\n{list}</ol></nav>\n</body></html>"
    )
}

fn package_document(
    project: &Project,
    manifest: &str,
    spine: &str,
    metadata_extra: &str,
) -> String {
    let modified = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"bookid\">\n\
         <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n\
         <dc:identifier id=\"bookid\">{}</dc:identifier>\n<dc:title>{}</dc:title>\n<dc:creator>{}</dc:creator>\n\
         <dc:language>en</dc:language>\n<dc:description>{}</dc:description>\n\
         <meta property=\"dcterms:modified\">{modified}</meta>\n{metadata_extra}</metadata>\n\
         <manifest>\n{manifest}</manifest>\n<spine>\n{spine}</spine>\n</package>\n",
        xml_escape(&project.id),
        xml_escape(&project.title),
        xml_escape(&project.author),
        xml_escape(&project.logline),
    )
}

/// Front matter, title page, contents, chapters and back matter, in reading
/// order, with the paragraph classes their bodies need.
fn book_pages(
    project: &Project,
    settings: &ExportSettings,
    classes: &mut ParagraphClasses,
) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    if settings.include_title_page {
        pages.push(Page {
            file: "titlepage.xhtml".into(),
            title: "Title page".into(),
            body: html_title_page(project, settings),
            in_nav: false,
        });
    }
    let sections = manuscript_sections(project, settings);
    // Filled in after the pages exist, because it lists them.
    let contents_page = || Page {
        file: "contents.xhtml".into(),
        title: settings.toc_heading().to_owned(),
        body: String::new(),
        in_nav: false,
    };
    let slot = toc_slot(project, settings);
    if settings.include_toc && slot == 0 {
        pages.push(contents_page());
    }
    for (n, doc) in front_matter(project, settings).into_iter().enumerate() {
        pages.push(Page {
            file: format!("front-{:03}.xhtml", n + 1),
            title: doc.display_title(),
            body: format!(
                "{}{}",
                matter_heading(doc),
                html_document_body(project, doc, settings, classes)
            ),
            in_nav: true,
        });
        if settings.include_toc && slot == n + 1 {
            pages.push(contents_page());
        }
    }
    let mut run_on_target: Option<usize> = None;
    let listed: std::collections::HashMap<usize, String> = contents_items(&sections, settings).into_iter().collect();
    for (index, section) in sections.iter().enumerate() {
        let title = listed.get(&index).cloned().unwrap_or_else(|| section_label(&sections, index, settings));
        // A script prints only what the writer typed, as in the PDF; its title
        // still names the page in the reader's menu. An untitled chapter prints
        // no heading, but still has a name there.
        let heading = if section.doc.medium.is_script() || section_title(&sections, index, settings).is_empty() {
            String::new()
        } else {
            format!("<h1 class=\"heading chapter\">{}</h1>\n", xml_escape(&title))
        };
        let body = format!(
            "{heading}{}",
            html_document_body(project, section.doc, settings, classes)
        );
        // Scenes of a script run on from the document before, as in the other
        // formats; only a chapter-level document starts a new file.
        if section.doc.medium.is_script() && !starts_new_page(section.doc) {
            if let Some(previous) = run_on_target {
                pages[previous].body.push_str(&body);
                continue;
            }
        }
        run_on_target = Some(pages.len());
        pages.push(Page {
            file: format!("chapter-{:03}.xhtml", index + 1),
            title,
            body,
            in_nav: listed.contains_key(&index),
        });
    }
    for (n, doc) in back_matter(project, settings).into_iter().enumerate() {
        pages.push(Page {
            file: format!("back-{:03}.xhtml", n + 1),
            title: doc.display_title(),
            body: format!(
                "{}{}",
                matter_heading(doc),
                html_document_body(project, doc, settings, classes)
            ),
            in_nav: true,
        });
    }
    if let Some(contents) = pages.iter().position(|page| page.file == "contents.xhtml") {
        let list = contents_list(&pages);
        pages[contents].body = format!(
            "<h2 class=\"heading\">{}</h2>\n<nav class=\"toc\"><ol>\n{list}</ol></nav>\n",
            xml_escape(settings.toc_heading())
        );
    }
    pages
}

/// The book as the interface's e-reader preview draws it: the same pages and
/// stylesheet the EPUB carries, with pictures inline. The embedded fonts are
/// left out; the interface has its own copies of those faces.
pub struct EbookPreview {
    pub css: String,
    /// The cover as a data URI, when the book has one.
    pub cover: Option<String>,
    pub pages: Vec<EbookPage>,
}

/// One file of the book. `body` is XHTML in which all the writer's text is escaped.
pub struct EbookPage {
    pub file: String,
    pub title: String,
    pub body: String,
    /// Listed in the reader's table of contents.
    pub in_nav: bool,
}

pub fn ebook_preview(project: &Project, settings: &ExportSettings) -> EbookPreview {
    let settings = &*crate::scoped(settings);
    use base64::Engine;
    let mut classes = ParagraphClasses::default();
    classes.pictures = PictureMode::Embedded(settings.asset_root.clone());
    let pages = book_pages(project, settings, &mut classes)
        .into_iter()
        .map(|p| EbookPage { file: p.file, title: p.title, body: p.body, in_nav: p.in_nav })
        .collect();
    let css = stylesheet(project, settings, WebTarget::Epub, &classes);
    let cover = cover_image(project, settings).map(|(_, media, bytes)| {
        format!("data:{media};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
    });
    EbookPreview { css, cover, pages }
}

#[cfg(test)]
pub(crate) fn epub_manuscript(project: &Project, settings: &ExportSettings) -> Vec<u8> {
    try_epub_manuscript(project, settings).expect("epub")
}

pub(crate) fn try_epub_manuscript(project: &Project, settings: &ExportSettings) -> Result<Vec<u8>, String> {
    let mut classes = ParagraphClasses::default();
    classes.pictures = PictureMode::Packaged { root: settings.asset_root.clone(), files: Vec::new() };
    let mut pages = book_pages(project, settings, &mut classes);
    if pages.is_empty() {
        // Nothing was chosen for the book: it still needs one page to be valid.
        pages.push(Page {
            file: "chapter-001.xhtml".into(),
            title: project.title.clone(),
            body: String::new(),
            in_nav: true,
        });
    }
    let css = stylesheet(project, settings, WebTarget::Epub, &classes);
    let fonts = used_fonts(&css);
    let css = format!("{}{css}", font_face_css(&fonts));
    let cover = cover_image(project, settings);

    let mut buf = Vec::new();
    {
        let mut zip = ZipWriter::new(std::io::Cursor::new(&mut buf));
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut add = |name: &str, options: SimpleFileOptions, bytes: &[u8]| {
            zip_add(&mut zip, name, options, bytes)
        };

        // The mimetype entry must come first and be stored uncompressed.
        add("mimetype", stored, b"application/epub+zip")?;
        add("META-INF/container.xml", deflated, CONTAINER_XML.as_bytes())?;
        add("OEBPS/style.css", deflated, css.as_bytes())?;

        let mut manifest = String::new();
        let mut spine = String::new();
        let mut metadata_extra = String::new();

        for font in &fonts {
            add(&format!("OEBPS/fonts/{}", font.file), deflated, font.bytes)?;
            manifest.push_str(&format!(
                "<item id=\"{}\" href=\"fonts/{}\" media-type=\"font/ttf\"/>\n",
                epub_font_id(font.file),
                font.file
            ));
        }

        if let Some((ext, media, bytes)) = &cover {
            add(&format!("OEBPS/cover-image/cover.{ext}"), deflated, bytes)?;
            let page = xhtml_document(
                "Cover",
                &format!("<div class=\"cover\"><img src=\"cover-image/cover.{ext}\" alt=\"cover\"/></div>\n"),
            );
            add("OEBPS/cover.xhtml", deflated, page.as_bytes())?;
            manifest.push_str("<item id=\"cover\" href=\"cover.xhtml\" media-type=\"application/xhtml+xml\"/>\n");
            manifest.push_str(&format!(
                "<item id=\"cover-img\" href=\"cover-image/cover.{ext}\" media-type=\"{media}\" properties=\"cover-image\"/>\n"
            ));
            spine.push_str("<itemref idref=\"cover\"/>\n");
            metadata_extra.push_str("<meta name=\"cover\" content=\"cover-img\"/>\n");
        }

        for (index, page) in pages.iter().enumerate() {
            add(
                &format!("OEBPS/{}", page.file),
                deflated,
                xhtml_document(&page.title, &page.body).as_bytes(),
            )?;
            manifest.push_str(&format!(
                "<item id=\"f{index}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n",
                page.file
            ));
            spine.push_str(&format!("<itemref idref=\"f{index}\"/>\n"));
        }

        if let PictureMode::Packaged { files, .. } = &classes.pictures {
            for (index, (name, picture)) in files.iter().enumerate() {
                add(&format!("OEBPS/images/{name}"), deflated, &picture.bytes)?;
                manifest.push_str(&format!(
                    "<item id=\"pic{index}\" href=\"images/{name}\" media-type=\"{}\"/>\n",
                    picture.media
                ));
            }
        }
        add("OEBPS/nav.xhtml", deflated, nav_document(&pages, settings.toc_heading()).as_bytes())?;
        manifest.push_str("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
        manifest.push_str("<item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>\n");

        let opf = package_document(project, &manifest, &spine, &metadata_extra);
        add("OEBPS/content.opf", deflated, opf.as_bytes())?;
        zip.finish().map_err(|e| format!("Could not finish the EPUB: {e}"))?;
    }
    Ok(buf)
}

/// The heading of a front or back matter page; nothing when the document has no title.
fn matter_heading(doc: &Document) -> String {
    if doc.heading_title().is_empty() {
        String::new()
    } else {
        format!("<h2 class=\"heading\">{}</h2>\n", xml_escape(doc.heading_title()))
    }
}
