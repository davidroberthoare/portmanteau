//! PDF layout and drawing.
//!
//! Layout is deliberately separate from drawing. The layout step turns the
//! compiled manuscript into positioned lines and rules on fixed-size pages; it
//! has no PDF code and is shared by the PDF writer, the compile screen's page
//! estimate and the automated measurements in `tests`. Drawing then hands
//! finished lines to `krilla`, which embeds and subsets the bundled fonts and
//! writes the file.
//!
//! Scripts are laid out from the document's own stylesheet (film, TV or stage),
//! not from a single generic "screenplay" look. The compiler never invents
//! paragraphs: transitions such as `FADE IN:` are printed only when they are
//! real blocks in the document.

use crate::{prose_groups, Prose};
use crate::picture::{cover_picture, load_picture, picture_size_pt, LoadedPicture};
use portmanteau_core::{ImageObject, PictureAlign};
use std::path::PathBuf;
use portmanteau_core::{
    Alignment, Block, DocKind, Document, ElementKind, ElementStyle, ExportSettings, InlineContent,
    InlineMark, Project,
};
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::GlyphMetrics;
use skrifa::{FontRef, MetadataProvider};

use crate::{
    back_matter, front_matter, manuscript_sections, page_margins, paper_pt,
    script_scale, script_sheet, contents_entries, contents_items, section_title, ProseParagraph, SceneNumbers, script_cover_lines, ascent_pt, ScriptTitleLine, opens_script, TitleRole, starts_new_page, TITLE_PAGE_DROP,
};

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

const SERIF_REGULAR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationSerif-Regular.ttf"));
const SERIF_BOLD: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationSerif-Bold.ttf"));
const SERIF_ITALIC: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationSerif-Italic.ttf"));
const SANS_REGULAR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationSans-Regular.ttf"));
const SANS_BOLD: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationSans-Bold.ttf"));
const SANS_ITALIC: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationSans-Italic.ttf"));
const MONO_REGULAR: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationMono-Regular.ttf"));
const MONO_BOLD: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationMono-Bold.ttf"));
const MONO_ITALIC: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/LiberationMono-Italic.ttf"));
const FALLBACK: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/DejaVuSans.ttf"));

/// The font family a style asks for, reduced to the three families we bundle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Serif,
    Sans,
    Mono,
}

/// One concrete face. `fallback` is only set for characters the chosen face
/// does not carry; it keeps a symbol from disappearing from the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Face {
    pub family: Family,
    pub bold: bool,
    pub italic: bool,
    pub fallback: bool,
    /// Drawn with a line under or through the text.
    pub underline: bool,
    pub strike: bool,
    /// A marker-pen background behind the text.
    pub highlight: bool,
    /// A thin box round the text.
    /// A web address the text opens when clicked, as a number from
    /// `link_id` (0 = none). Kept in the face so that text with a different
    /// link is a different segment.
    pub link: u32,
    /// A footnote this text marks, as a number from `note_id` (0 = none): the
    /// page the line lands on carries the note at its foot.
    pub note: u32,
}

static NOTES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A number standing for a note's printed text ("¹ The text…").
fn note_id(text: &str) -> u32 {
    let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let index = notes.iter().position(|known| known == text).unwrap_or_else(|| {
        notes.push(text.to_string());
        notes.len() - 1
    });
    index as u32 + 1
}

fn note_text(id: u32) -> Option<String> {
    NOTES.lock().unwrap_or_else(|e| e.into_inner()).get(id.checked_sub(1)? as usize).cloned()
}

static LINKS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A number standing for `url` (the same number for the same address).
fn link_id(url: &str) -> u32 {
    let mut links = LINKS.lock().unwrap_or_else(|e| e.into_inner());
    let index = links.iter().position(|known| known == url).unwrap_or_else(|| {
        links.push(url.to_string());
        links.len() - 1
    });
    index as u32 + 1
}

fn link_url(id: u32) -> Option<String> {
    let links = LINKS.lock().unwrap_or_else(|e| e.into_inner());
    links.get(id.checked_sub(1)? as usize).cloned()
}

impl Face {
    pub fn new(family: Family, bold: bool, italic: bool) -> Self {
        Self {
            family,
            bold,
            italic,
            fallback: false,
            underline: false,
            strike: false,
            highlight: false,
            link: 0,
            note: 0,
        }
    }

    fn with_note(self, note: u32) -> Self {
        Self { note, ..self }
    }

    /// The same face, opening `link` (a number from `link_id`) when clicked.
    fn with_link(self, link: u32) -> Self {
        Self { link, ..self }
    }

    /// The same face on a marker-pen background when `on`.
    fn with_highlight(self, on: bool) -> Self {
        Self { highlight: self.highlight || on, ..self }
    }


    /// The same face with a line under or through it, or raised/lowered.
    pub fn with_decoration(self, underline: bool, strike: bool) -> Self {
        Self {
            underline: self.underline || underline,
            strike: self.strike || strike,
            ..self
        }
    }

    fn fallback() -> Self {
        Self {
            family: Family::Sans,
            bold: false,
            italic: false,
            fallback: true,
            underline: false,
            strike: false,
            highlight: false,
            link: 0,
            note: 0,
        }
    }

    /// Resolve a style's family name. Empty or unknown names fall back to the
    /// document's body family, as the other writers do.
    pub fn from_style(style: &ElementStyle, fallback_font: &str) -> Self {
        let name = if style.font.trim().is_empty() {
            fallback_font
        } else {
            style.font.as_str()
        };
        Self::new(family_for_name(name), false, style.italic)
    }

    fn with_marks(self, bold: bool, italic: bool) -> Self {
        Self {
            bold: self.bold || bold,
            italic: self.italic || italic,
            ..self
        }
    }

    fn index(self) -> usize {
        if self.fallback {
            return 9;
        }
        match (self.family, self.bold, self.italic) {
            (Family::Serif, true, _) => 1,
            (Family::Serif, false, true) => 2,
            (Family::Serif, false, false) => 0,
            (Family::Sans, true, _) => 4,
            (Family::Sans, false, true) => 5,
            (Family::Sans, false, false) => 3,
            (Family::Mono, true, _) => 7,
            (Family::Mono, false, true) => 8,
            (Family::Mono, false, false) => 6,
        }
    }

}

fn family_for_name(name: &str) -> Family {
    let name = name.to_ascii_lowercase();
    if name.contains("mono") || name.contains("courier") {
        Family::Mono
    } else if name.contains("sans") || name.contains("helvetica") || name.contains("arial") {
        Family::Sans
    } else {
        Family::Serif
    }
}

struct MeasuredFace {
    font: FontRef<'static>,
    metrics: GlyphMetrics<'static>,
    upem: f32,
}

impl MeasuredFace {
    fn new(data: &'static [u8]) -> Self {
        let font = FontRef::from_index(data, 0)
            .unwrap_or_else(|_| panic!("bundled font could not be parsed"));
        let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
        let upem = font
            .metrics(Size::unscaled(), LocationRef::default())
            .units_per_em
            .max(1) as f32;
        Self {
            font,
            metrics,
            upem,
        }
    }

    fn has_char(&self, c: char) -> bool {
        self.font.charmap().map(c).is_some()
    }

    fn advance(&self, c: char, size: f32) -> f32 {
        let Some(gid) = self.font.charmap().map(c) else {
            return 0.0;
        };
        self.metrics.advance_width(gid).unwrap_or(0.0) * size / self.upem
    }
}

fn metrics() -> &'static [MeasuredFace; 10] {
    use std::sync::OnceLock;
    static METRICS: OnceLock<[MeasuredFace; 10]> = OnceLock::new();
    METRICS.get_or_init(|| {
        [
            MeasuredFace::new(SERIF_REGULAR),
            MeasuredFace::new(SERIF_BOLD),
            MeasuredFace::new(SERIF_ITALIC),
            MeasuredFace::new(SANS_REGULAR),
            MeasuredFace::new(SANS_BOLD),
            MeasuredFace::new(SANS_ITALIC),
            MeasuredFace::new(MONO_REGULAR),
            MeasuredFace::new(MONO_BOLD),
            MeasuredFace::new(MONO_ITALIC),
            MeasuredFace::new(FALLBACK),
        ]
    })
}

fn face_for_char(c: char, base: Face) -> Face {
    if base.fallback || c.is_whitespace() {
        return base;
    }
    let measured = &metrics()[base.index()];
    if measured.has_char(c) {
        base
    } else {
        Face::fallback().with_decoration(base.underline, base.strike).with_highlight(base.highlight)
    }
}

fn char_width(c: char, face: Face, size: f32) -> f32 {
    metrics()[face.index()].advance(c, size)
}

/// Width of a single face's text at a size, in points.
pub fn text_width(text: &str, face: Face, size: f32) -> f32 {
    text.chars().map(|c| char_width(c, face, size)).sum()
}

// ---------------------------------------------------------------------------
// Layout model
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PdfSegment {
    pub text: String,
    pub face: Face,
}

#[derive(Clone, Debug)]
pub struct PdfText {
    /// Left edge of the text, in points from the page's left edge.
    pub x: f32,
    /// Baseline, in points from the page's top edge (krilla draws y-down).
    pub baseline: f32,
    pub size: f32,
    pub segments: Vec<PdfSegment>,
    /// The document text this line was set from, when it is document text
    /// (not a title page, heading or page number).
    pub source: Option<PdfSource>,
}

/// Where a laid-out line came from in its document. The editor uses it to turn
/// a click on a page into a caret.
#[derive(Clone, Debug)]
pub struct PdfSource {
    pub doc_id: std::sync::Arc<str>,
    /// Paragraph index within the document.
    pub paragraph: usize,
    /// Characters into the paragraph where this piece of the line starts
    /// (approximate by a few characters: wrapping drops the spaces it breaks on).
    pub offset: usize,
    /// Which line of the paragraph this is, and how many it has.
    pub line: usize,
    pub lines: usize,
}

/// The source a flow stamps on lines until told otherwise.
#[derive(Clone)]
struct LineSource {
    paragraph: usize,
    offset: usize,
    line: usize,
    lines: usize,
}

/// A clickable area on a page that jumps to another page of the document.
#[derive(Clone, Debug)]
pub struct PdfJump {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// 0-based page the click goes to.
    pub page: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PdfPageLayout {
    pub items: Vec<PdfText>,
    /// Clickable areas that jump to other pages (the Contents entries).
    pub jumps: Vec<PdfJump>,
    /// Pictures on the page.
    pub images: Vec<PdfImage>,
    /// Boxes drawn round whole paragraphs.
    pub boxes: Vec<PdfBox>,
}

/// A box round (part of) a paragraph, in points from the page's top-left corner.
#[derive(Clone, Debug)]
pub struct PdfBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Which sides are ruled. A box broken over two pages is open where it breaks.
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
    /// Thickness of the rule, points.
    pub stroke: f32,
}

/// The box round the paragraph being set: what it covers of one page so far.
struct BoxRun {
    page: usize,
    top: f32,
    bottom: f32,
    /// Left edge and measure of the text, within the text frame.
    indent: f32,
    width: f32,
    /// This is the paragraph's first piece, so it has the top rule.
    first: bool,
}

impl PdfPageLayout {
    /// Nothing on the page yet: no text and no pictures.
    pub fn is_blank(&self) -> bool {
        self.items.is_empty() && self.images.is_empty()
    }
}

/// A picture placed on a page, in points from the page's top-left corner.
#[derive(Clone, Debug)]
pub struct PdfImage {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub picture: std::sync::Arc<LoadedPicture>,
    /// The project-relative asset it came from, for previews.
    pub asset_id: String,
}

#[derive(Clone, Debug)]
pub struct PdfLayoutSection {
    pub label: String,
    /// The binder document this section prints, when it is one (not the
    /// generated title page or contents).
    pub doc_id: Option<String>,
    /// 0-based index of the section's first page.
    pub start_page: usize,
    /// How many pages the section touches. Script documents run on from one
    /// another, so neighbours can share a page and these counts can sum to
    /// more than the manuscript's pages.
    pub page_count: usize,
}

#[derive(Clone, Debug)]
pub struct PdfLayout {
    pub width: f32,
    pub height: f32,
    pub pages: Vec<PdfPageLayout>,
    pub sections: Vec<PdfLayoutSection>,
}

impl PdfLayout {
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}

/// One styled character. Keeping individual characters lets line breaking mix
/// the requested face with the fallback face for symbols it does not carry.
#[derive(Clone, Copy, Debug)]
struct StyledChar {
    c: char,
    face: Face,
}

fn push_text(chars: &mut Vec<StyledChar>, text: &str, face: Face) {
    for c in text.chars() {
        if c == '\r' {
            continue;
        }
        // The fonts have no tab: it prints as an em space.
        let c = if c == '\t' { '\u{2003}' } else { c };
        chars.push(StyledChar {
            c,
            face: face_for_char(c, face),
        });
    }
}

fn chars_width(chars: &[StyledChar], size: f32) -> f32 {
    chars
        .iter()
        .map(|styled| char_width(styled.c, styled.face, size))
        .sum()
}

/// Greedy word wrap measured with the real embedded fonts. A word longer than
/// the column is broken at a character boundary rather than running off the
/// page. Explicit newlines force a break.
fn wrap_chars(chars: &[StyledChar], max_width: f32, size: f32) -> Vec<Vec<StyledChar>> {
    wrap_chars_with(chars, size, |_| max_width)
}

/// Like `wrap_chars`, but each line may have its own measure (text running
/// beside a picture is narrower than text below it): `width_for(n)` is the
/// width of the n-th line (0-based).
fn wrap_chars_with(
    chars: &[StyledChar],
    size: f32,
    mut width_for: impl FnMut(usize) -> f32,
) -> Vec<Vec<StyledChar>> {
    let mut lines: Vec<Vec<StyledChar>> = Vec::new();
    let mut line: Vec<StyledChar> = Vec::new();
    let mut width = 0.0f32;
    let mut last_space: Option<usize> = None;

    for &styled in chars {
        let max_width = width_for(lines.len()).max(4.0);
        if styled.c == '\n' {
            trim_trailing_spaces(&mut line);
            lines.push(std::mem::take(&mut line));
            width = 0.0;
            last_space = None;
            continue;
        }
        let advance = char_width(styled.c, styled.face, size);
        if width + advance > max_width && !line.is_empty() {
            if styled.c == ' ' {
                // A trailing space never pushes the last word onto the next
                // line; it is trimmed and the break happens after that word.
                trim_trailing_spaces(&mut line);
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                width = 0.0;
                last_space = None;
                continue;
            }
            if let Some(split) = last_space {
                let tail: Vec<StyledChar> = line.split_off(split);
                trim_trailing_spaces(&mut line);
                lines.push(std::mem::take(&mut line));
                line = tail;
                while line.first().is_some_and(|s| s.c == ' ') {
                    line.remove(0);
                }
                width = chars_width(&line, size);
                last_space = line.iter().rposition(|s| s.c == ' ');
            } else {
                lines.push(std::mem::take(&mut line));
                width = 0.0;
                last_space = None;
            }
        }
        if styled.c == ' ' {
            last_space = Some(line.len());
        }
        width += advance;
        line.push(styled);
    }
    trim_trailing_spaces(&mut line);
    lines.push(line);
    if lines.len() > 1 && lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        lines.push(Vec::new());
    }
    lines
}

fn trim_trailing_spaces(line: &mut Vec<StyledChar>) {
    while line.last().is_some_and(|s| s.c == ' ') {
        line.pop();
    }
}

fn segments(chars: &[StyledChar]) -> Vec<PdfSegment> {
    let mut out: Vec<PdfSegment> = Vec::new();
    for styled in chars {
        if styled.c == '\n' || styled.c == '\r' {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.face == styled.face => last.text.push(styled.c),
            _ => out.push(PdfSegment {
                text: styled.c.to_string(),
                face: styled.face,
            }),
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Frame {
    width: f32,
    height: f32,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

impl Frame {
    fn content_width(&self) -> f32 {
        (self.width - self.left - self.right).max(24.0)
    }

}

struct Flow {
    frame: Frame,
    pages: Vec<PdfPageLayout>,
    current: PdfPageLayout,
    cursor: f32,
    /// The document whose text is being set, and the line of it in hand.
    doc: Option<std::sync::Arc<str>>,
    line: Option<LineSource>,
    /// The project folder pictures are read from.
    asset_root: Option<PathBuf>,
    /// Pages that will be inserted ahead of this flow's pages afterwards (the
    /// contents page), so the real page parity is known while laying out.
    parity_shift: usize,
    /// A picture that text runs past, until the text is below it.
    float: Option<FloatBox>,
    /// Footnotes: the next number in this chapter, the face and size they are
    /// set in, and the notes (and the height they take) at the foot of the page
    /// being filled.
    note_number: usize,
    note_face: Option<(Face, f32)>,
    foot: Vec<u32>,
    foot_height: f32,
}

/// A wrapped picture's claim on one side of the page.
#[derive(Clone, Copy)]
struct FloatBox {
    /// The page it sits on (the index of the page being filled when placed).
    page: usize,
    on_left: bool,
    /// How much of the measure it takes, padding included.
    taken: f32,
    /// Text lines starting above this point are narrowed.
    bottom: f32,
}

impl Flow {
    /// The side and width a line starting at `y` must give up to a wrapped picture.
    fn float_at(&self, y: f32) -> Option<(bool, f32)> {
        self.float
            .filter(|f| f.page == self.pages.len() && y < f.bottom - 0.01)
            .map(|f| (f.on_left, f.taken))
    }

    fn with_pages(frame: Frame, pages: Vec<PdfPageLayout>) -> Self {
        Self {
            pages,
            current: PdfPageLayout::default(),
            cursor: frame.top,
            frame,
            doc: None,
            line: None,
            asset_root: None,
            parity_shift: 0,
            float: None,
            note_number: 0,
            note_face: None,
            foot: Vec::new(),
            foot_height: 0.0,
        }
    }

    /// The lines of note `id`, set at the foot of the page, and their leading.
    fn note_lines(&self, id: u32) -> (Vec<Vec<StyledChar>>, f32, f32) {
        let Some((face, size)) = self.note_face else { return (Vec::new(), 8.0, 10.0) };
        let text = note_text(id).unwrap_or_default();
        let mut chars = Vec::new();
        push_text(&mut chars, &text, face);
        (wrap_chars(&chars, self.frame.content_width(), size), size, size * 1.25)
    }

    fn note_height(&self, id: u32) -> f32 {
        let (lines, _, leading) = self.note_lines(id);
        lines.len() as f32 * leading + 2.0
    }

    /// Room kept clear above the foot: the footnote rule and the notes so far.
    fn foot_reserve(&self) -> f32 {
        if self.foot.is_empty() { 0.0 } else { self.foot_height + FOOT_RULE_GAP }
    }

    /// Put the page's footnotes at its foot, under a short rule.
    fn draw_footnotes(&mut self) {
        if self.foot.is_empty() {
            return;
        }
        let Some((face, size)) = self.note_face else { return };
        let bottom = self.frame.height - self.frame.bottom;
        let mut y = bottom - self.foot_height;
        let rule = "—".repeat(8);
        let mut chars = Vec::new();
        push_text(&mut chars, &rule, face);
        self.current.items.push(PdfText {
            x: self.frame.left,
            baseline: y - FOOT_RULE_GAP * 0.35,
            size: size * 0.8,
            segments: segments(&chars),
            source: None,
        });
        for id in std::mem::take(&mut self.foot) {
            let (lines, size, leading) = self.note_lines(id);
            for line in &lines {
                self.current.items.push(PdfText {
                    x: self.frame.left,
                    baseline: y + size * 0.8,
                    size,
                    segments: segments(line),
                    source: None,
                });
                y += leading;
            }
            y += 2.0;
        }
        self.foot_height = 0.0;
    }

    /// A picture on a line of its own, `width` x `height` points, aligned in the
    /// measure that starts at `left` and is `available` wide. A picture too tall
    /// for what is left of the page moves to the next one.
    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        image: &ImageObject,
        picture: std::sync::Arc<LoadedPicture>,
        (width, height): (f32, f32),
        left: f32,
        available: f32,
        align: Alignment,
        gap_before: f32,
        caption_room: f32,
    ) {
        // A picture on a line of its own starts below any picture beside text.
        if let Some(f) = self.float.filter(|f| f.page == self.pages.len()) {
            self.cursor = self.cursor.max(f.bottom);
        }
        let gap = if self.current.is_blank() { 0.0 } else { gap_before.max(0.0) };
        // A caption stays on the picture's page: room for its first line is
        // asked for up front.
        self.ensure(gap + height + caption_room);
        self.cursor += gap;
        let x = match align {
            Alignment::Right => left + (available - width).max(0.0),
            Alignment::Center => left + (available - width).max(0.0) * 0.5,
            Alignment::Left | Alignment::Justify => left,
        };
        self.current.images.push(PdfImage {
            x,
            y: self.cursor,
            width,
            height,
            picture,
            asset_id: image.asset_id.clone(),
        });
        self.cursor += height;
    }

    /// The 0-based page the next line of text lands on. A section that starts
    /// by running on from the previous text starts on the page still being
    /// filled, not the one after it.
    fn here(&self) -> usize {
        self.pages.len()
    }

    fn page_index(&self) -> usize {
        self.pages.len() + usize::from(!self.current.is_blank())
    }

    fn finish_page(&mut self) {
        self.draw_footnotes();
        if !self.current.is_blank() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        self.cursor = self.frame.top;
    }

    /// Break the page, then leave one blank if the next would be left-hand, so a
    /// chapter opens on a right-hand page (odd page number, even 0-based index).
    fn page_break_to_right(&mut self) {
        self.finish_page();
        if (self.pages.len() + self.parity_shift) % 2 == 1 {
            self.pages.push(PdfPageLayout::default());
        }
        self.cursor = self.frame.top;
    }

    fn page_break(&mut self) {
        self.finish_page();
        self.cursor = self.frame.top;
    }

    fn ensure(&mut self, height: f32) {
        if self.cursor + height > self.frame.height - self.frame.bottom - self.foot_reserve() + 0.01
            && !self.current.is_blank()
        {
            self.finish_page();
        }
    }

    fn space(&mut self, height: f32) {
        if self.current.is_blank() || height <= 0.0 {
            return;
        }
        self.cursor += height;
    }

    /// Grow the box round the paragraph being set by the line just placed,
    /// starting a new piece when that line opened a new page.
    fn box_line(&mut self, open: &mut Option<BoxRun>, style: &ElementStyle, scale: f32, leading: f32, indent: f32, width: f32) {
        if !style.has_border() {
            return;
        }
        let page = self.pages.len();
        let (top, bottom) = (self.cursor - leading, self.cursor);
        if let Some(run) = open {
            if run.page == page {
                run.bottom = bottom;
                return;
            }
        }
        let first = open.is_none();
        if let Some(done) = open.replace(BoxRun { page, top, bottom, indent, width, first }) {
            self.add_box(done, style, scale, false);
        }
    }

    /// Record one piece of a box; `last` gives it the bottom rule.
    fn add_box(&mut self, run: BoxRun, style: &ElementStyle, scale: f32, last: bool) {
        let pad = style.border_padding.max(0.0) * scale;
        let y = if run.first { run.top - pad } else { run.top };
        let boxed = PdfBox {
            x: self.frame.left + run.indent - pad,
            y,
            width: run.width + pad * 2.0,
            height: run.bottom + if last { pad } else { 0.0 } - y,
            top: style.border_top && run.first,
            right: style.border_right,
            bottom: style.border_bottom && last,
            left: style.border_left,
            stroke: style.border_width.max(0.0) * scale,
        };
        if run.page == self.pages.len() {
            self.current.boxes.push(boxed);
        } else if let Some(finished) = self.pages.get_mut(run.page) {
            finished.boxes.push(boxed);
        }
    }

    fn text_line(
        &mut self,
        chars: &[StyledChar],
        x: f32,
        size: f32,
        leading: f32,
        gap_before: f32,
    ) {
        self.place(&[(x, chars)], size, leading, gap_before);
    }

    /// A line stretched to `available` points by widening the gaps between
    /// words. A line with a single word, or one already wider than the measure,
    /// is set flush left instead.
    fn text_line_justified(
        &mut self,
        chars: &[StyledChar],
        x: f32,
        available: f32,
        size: f32,
        leading: f32,
        gap_before: f32,
    ) {
        let words: Vec<&[StyledChar]> = chars
            .split(|styled| styled.c == ' ')
            .filter(|word| !word.is_empty())
            .collect();
        let natural: f32 = words.iter().map(|word| chars_width(word, size)).sum();
        if words.len() < 2 || natural >= available {
            return self.text_line(chars, x, size, leading, gap_before);
        }
        let gap = (available - natural) / (words.len() - 1) as f32;
        let mut cursor = x;
        let mut pieces = Vec::with_capacity(words.len());
        for word in words {
            pieces.push((cursor, word));
            cursor += chars_width(word, size) + gap;
        }
        self.place(&pieces, size, leading, gap_before);
    }

    /// One baseline carrying one or more separately positioned runs.
    fn place(
        &mut self,
        pieces: &[(f32, &[StyledChar])],
        size: f32,
        leading: f32,
        gap_before: f32,
    ) {
        let gap = if self.current.is_blank() {
            0.0
        } else {
            gap_before.max(0.0)
        };
        // Footnotes marked on this line go at the foot of this page: they need
        // room there, or the line moves to the next page with them.
        let mut fresh: Vec<u32> = Vec::new();
        for (_, chars) in pieces {
            for styled in chars.iter() {
                if styled.face.note != 0 && !fresh.contains(&styled.face.note) && !self.foot.contains(&styled.face.note) {
                    fresh.push(styled.face.note);
                }
            }
        }
        if !fresh.is_empty() {
            let extra: f32 = fresh.iter().map(|id| self.note_height(*id)).sum();
            let rule = if self.foot.is_empty() { FOOT_RULE_GAP } else { 0.0 };
            if self.cursor + gap + leading + self.foot_height + extra + rule
                > self.frame.height - self.frame.bottom + 0.01
                && !self.current.is_blank()
            {
                self.finish_page();
            }
        }
        self.ensure(gap + leading);
        self.cursor += gap;
        for id in fresh {
            self.foot_height += self.note_height(id);
            self.foot.push(id);
        }
        let baseline = self.cursor + size * 0.80;
        // Pieces of one justified line are separate words; each knows how far
        // into the line it starts (a word and the space after it).
        let mut piece_offset = 0usize;
        for (x, chars) in pieces {
            let segments = segments(chars);
            if !segments.is_empty() {
                let source = match (&self.doc, &self.line) {
                    (Some(doc), Some(line)) => Some(PdfSource {
                        doc_id: doc.clone(),
                        paragraph: line.paragraph,
                        offset: line.offset + piece_offset,
                        line: line.line,
                        lines: line.lines,
                    }),
                    _ => None,
                };
                self.current.items.push(PdfText {
                    x: *x,
                    baseline,
                    size,
                    segments,
                    source,
                });
            }
            piece_offset += chars.len() + 1;
        }
        self.cursor += leading;
    }

    fn finish(mut self) -> Vec<PdfPageLayout> {
        self.draw_footnotes();
        if !self.current.is_blank() {
            self.pages.push(self.current);
        }
        if self.pages.is_empty() {
            self.pages.push(PdfPageLayout::default());
        }
        self.pages
    }
}

/// Space between the last line of text and the first footnote (the rule sits in it).
const FOOT_RULE_GAP: f32 = 10.0;

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Lay out the compiled manuscript. This is the single source of truth for
/// pagination, including the page estimate shown on the Compile screen.
pub fn pdf_layout(project: &Project, settings: &ExportSettings) -> PdfLayout {
    let project = &*crate::prepared(project);
    let settings = &*crate::scoped(settings);
    let plan = project.compile_plan(settings);
    if plan.kind.is_script() {
        script_layout(project, settings)
    } else {
        let mut layout = prose_layout(project, settings, None);
        if settings.mirror_margins {
            mirror_pages(&mut layout, project, settings);
        }
        add_cover_page(&mut layout, project, settings);
        layout
    }
}

/// How many pages sections took, by a fingerprint of everything that decides it. Each prose
/// section starts on a new page, so an unchanged chapter need not be set again just to be
/// counted, which in a long book is most of the work after every pause in typing.
static SECTION_PAGES: std::sync::Mutex<Option<std::collections::HashMap<u64, usize>>> = std::sync::Mutex::new(None);
/// Every edit adds an entry; start over before they pile up.
const SECTION_PAGES_KEPT: usize = 20_000;

struct SectionCounter {
    /// Hash of the settings and styles all sections share.
    base: u64,
}

impl SectionCounter {
    fn new(project: &Project, settings: &ExportSettings) -> Self {
        Self { base: fingerprint(0, &(settings, &project.style_sheets, &project.styles)) }
    }

    /// Set one section with `set`, or, if it has been counted before, just leave that many
    /// empty pages in its place.
    fn flow(&self, flow: &mut Flow, doc: &Document, title: &str, set: impl FnOnce(&mut Flow)) {
        let key = fingerprint(self.base, &(title, &doc.style_sheet_id, &doc.content, &doc.synopsis, &doc.notes));
        let start = flow.here();
        let known = SECTION_PAGES.lock().ok().and_then(|c| c.as_ref()?.get(&key).copied());
        if let Some(pages) = known {
            flow.pages.extend((0..pages).map(|_| PdfPageLayout::default()));
            return;
        }
        set(flow);
        let pages = flow.page_index() - start;
        if let Ok(mut cache) = SECTION_PAGES.lock() {
            let cache = cache.get_or_insert_with(Default::default);
            if cache.len() >= SECTION_PAGES_KEPT {
                cache.clear();
            }
            cache.insert(key, pages);
        }
    }
}

fn fingerprint(seed: u64, value: &impl serde::Serialize) -> u64 {
    struct Hashing(std::collections::hash_map::DefaultHasher);
    impl std::io::Write for Hashing {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            std::hash::Hasher::write(&mut self.0, bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut hashing = Hashing(Default::default());
    std::hash::Hasher::write_u64(&mut hashing.0, seed);
    // Writing to a hasher cannot fail, and these types always serialise.
    let _ = serde_json::to_writer(std::io::BufWriter::new(&mut hashing), value);
    std::hash::Hasher::finish(&hashing.0)
}

/// A sample of the file's bytes names the cover, so the preview never shows a
/// stale texture after the cover is replaced.
fn cover_asset_id(picture: &LoadedPicture) -> String {
    let sum = picture
        .bytes
        .iter()
        .step_by((picture.bytes.len() / 64).max(1))
        .fold(0u64, |acc, b| acc.wrapping_mul(131).wrapping_add(u64::from(*b)));
    format!("cover:{sum}")
}

/// The cover picture as a first page of its own, fitted to the whole sheet. It
/// goes in last, after margins, contents and page numbers are settled, so it
/// is not counted, numbered or mirrored: the title page stays page one.
fn add_cover_page(layout: &mut PdfLayout, project: &Project, settings: &ExportSettings) {
    let Some(picture) = cover_picture(project, settings) else {
        return;
    };
    let (pw, ph) = (layout.width, layout.height);
    let scale = (pw / picture.px.0 as f32).min(ph / picture.px.1 as f32);
    let (width, height) = (picture.px.0 as f32 * scale, picture.px.1 as f32 * scale);
    let asset_id = cover_asset_id(&picture);
    let page = PdfPageLayout {
        items: Vec::new(),
        jumps: Vec::new(),
        boxes: Vec::new(),
        images: vec![PdfImage {
            x: (pw - width) * 0.5,
            y: (ph - height) * 0.5,
            width,
            height,
            picture,
            asset_id,
        }],
    };
    layout.pages.insert(0, page);
    for section in &mut layout.sections {
        section.start_page += 1;
    }
    layout.sections.insert(
        0,
        PdfLayoutSection {
            label: "Cover".into(),
            doc_id: None,
            start_page: 0,
            page_count: 1,
        },
    );
}

/// Book margins. The layout is set with the inside margin on the left, as on a
/// right-hand page; on every left-hand page (the 2nd, 4th, …) the text block
/// moves over so the inside margin is on the right. The block keeps its width,
/// so line breaks and page counts do not change.
fn mirror_pages(layout: &mut PdfLayout, project: &Project, settings: &ExportSettings) {
    let margins = page_margins(project, settings);
    let shift = margins.right - margins.left;
    if shift.abs() < 0.01 {
        return;
    }
    for page in layout.pages.iter_mut().skip(1).step_by(2) {
        for item in &mut page.items {
            item.x += shift;
        }
        for image in &mut page.images {
            image.x += shift;
        }
    }
}

/// Real page counts for every document, from the PDF layout.
#[derive(Clone, Debug, Default)]
pub struct PageCounts {
    /// Pages each included document touches, by document id. Documents left out
    /// of every compile (excluded, in Research) have no entry.
    pub by_doc: std::collections::HashMap<String, usize>,
    /// Pages in the manuscripts, one per manuscript type present (a project
    /// with a novel and a pilot has a book and a script).
    pub total: usize,
}

impl PageCounts {
    /// "3", or "–" for a document no compile includes.
    pub fn label(&self, doc_id: &str) -> String {
        self.by_doc
            .get(doc_id)
            .map_or_else(|| "–".to_string(), |pages| pages.to_string())
    }
}

/// Lay out each manuscript type the project contains (with the project's PDF
/// settings) and report how many pages every document takes. Scenes that run
/// on from one another can share a page, so counts are pages *touched* and may
/// sum to more than the manuscript's pages.
pub fn page_counts(project: &Project) -> PageCounts {
    let project = &*crate::prepared(project);
    let mut kinds: Vec<portmanteau_core::CompileType> = Vec::new();
    for doc in project.documents.iter().filter(|doc| !doc.kind.is_folder()) {
        let kind = portmanteau_core::CompileType::from_medium(doc.medium);
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    let mut counts = PageCounts::default();
    for kind in kinds {
        let mut settings = project.settings_for(portmanteau_core::ExportKind::Pdf);
        settings.compile_type = Some(kind);
        settings.scope = portmanteau_core::CompileScope::Everything;
        let layout = if kind.is_script() {
            // Scenes run on from one another, so a script is laid out whole.
            pdf_layout(project, &settings)
        } else {
            // As `pdf_layout`, less the margins and cover, which change no count here.
            let settings = crate::scoped(&settings);
            prose_layout(project, &settings, Some(&SectionCounter::new(project, &settings)))
        };
        if layout.sections.iter().all(|section| section.doc_id.is_none()) {
            continue;
        }
        counts.total += layout.page_count();
        for section in &layout.sections {
            let Some(id) = &section.doc_id else { continue };
            counts.by_doc.insert(id.clone(), section.page_count);
        }
    }
    counts
}

/// The number of pages the PDF writer will produce.
pub fn pdf_page_count(project: &Project, settings: &ExportSettings) -> usize {
    pdf_layout(project, settings).page_count()
}

/// Render the compiled manuscript as PDF bytes.
pub fn pdf_manuscript(project: &Project, settings: &ExportSettings) -> Vec<u8> {
    try_pdf_manuscript(project, settings)
        .unwrap_or_else(|error| panic!("the PDF could not be written: {error}"))
}

/// The PDF as bytes, or the reason it could not be written.
pub(crate) fn try_pdf_manuscript(project: &Project, settings: &ExportSettings) -> Result<Vec<u8>, String> {
    let layout = pdf_layout(project, settings);
    draw(project, &layout)
}

// ---------------------------------------------------------------------------
// Scripts
// ---------------------------------------------------------------------------

fn script_layout(project: &Project, settings: &ExportSettings) -> PdfLayout {
    let plan = project.compile_plan(settings);
    let included: Vec<&Document> = plan
        .included
        .iter()
        .copied()
        .filter(|doc| !matches!(doc.kind, DocKind::FrontMatter | DocKind::BackMatter))
        .collect();
    let sheet = script_sheet(project, settings);
    let (width, height) = paper_pt(settings);
    // A script sheet is designed for US Letter: 12 pt Courier, 1.5" left and
    // 1" elsewhere, 3.5" of dialogue. On a narrower page, scaling only the
    // indents leaves the type and margins huge relative to the page. Scale the
    // whole sheet instead, so a smaller page is the Letter page reduced — the
    // same look as the editor's paper. Letter itself stays exactly 1:1.
    let scale = script_scale(settings);
    let margins = page_margins(project, settings);
    let frame = Frame {
        width,
        height,
        left: margins.left,
        right: margins.right,
        top: margins.top,
        bottom: margins.bottom,
    };

    let fallback_font = sheet
        .style("action")
        .map(|style| style.format.font.clone())
        .filter(|font| !font.trim().is_empty())
        .unwrap_or_else(|| "Courier New".to_string());
    let title_face = Face::from_style(
        &sheet
            .style("action")
            .map(|style| style.format.clone())
            .unwrap_or_default(),
        &fallback_font,
    );

    let mut pages: Vec<PdfPageLayout> = Vec::new();
    let mut sections: Vec<PdfLayoutSection> = Vec::new();

    if settings.include_title_page {
        pages.push(script_title_page(project, settings, &frame, title_face));
        sections.push(PdfLayoutSection {
            label: "Title page".into(),
            doc_id: None,
            start_page: 0,
            page_count: 1,
        });
    }

    let mut flow = Flow::with_pages(frame, pages);
    let mut scenes = SceneNumbers::default();

    for (index, doc) in included.iter().enumerate() {
        if index > 0 && starts_new_page(doc) {
            flow.page_break();
        }
        let start = flow.here();
        let doc_sheet = project.style_sheet_for(doc);
        // Blocks keep their paragraph index: dropping blank ones must not
        // shift which paragraph a laid-out line points back at.
        let mut blocks: Vec<(usize, Block)> =
            crate::screenplay_blocks(project, doc).into_iter().enumerate().collect();
        // Blank blocks are not content; the writer never inserts separators or
        // transitions of its own.
        blocks.retain(|(_, block)| !block.text.trim().is_empty());
        flow.doc = Some(doc.id.as_str().into());

        // Dual dialogue: a pair of speakers set side by side. `skip_to` jumps over
        // the blocks a pair has already drawn.
        let plain_blocks: Vec<Block> = blocks.iter().map(|(_, b)| b.clone()).collect();
        let pairs = portmanteau_core::script::dual_groups(&plain_blocks);
        let mut skip_to = 0usize;

        for (position, (paragraph_index, block)) in blocks.iter().enumerate() {
            if position < skip_to {
                continue;
            }
            if let Some(pair) = pairs.iter().find(|pair| pair.left.start == position) {
                let drawn = flow_dual_dialogue(
                    &mut flow,
                    &frame,
                    scale,
                    &blocks[pair.left.clone()],
                    &blocks[pair.right.clone()],
                    &doc_sheet,
                    project,
                    settings,
                    &fallback_font,
                );
                if drawn {
                    skip_to = pair.right.end;
                    continue;
                }
            }
            // The project's style, unless this format's own settings deliberately
            // differ from it (Compile edits only the format).
            let resolved = doc_sheet
                .style(style_id_for(block.kind))
                .map(|style| project.paragraph_format_for(style, &settings.styles))
                .unwrap_or_else(|| settings.styles.style_for_kind(block.kind).clone());
            let format = &resolved;
            let uppercase = format.uppercase;
            let text = if uppercase {
                block.text.to_uppercase()
            } else {
                block.text.clone()
            };
            let text = scenes.apply(block.kind, text, settings.include_scene_numbers);
            let size = format.size.max(7.0) * scale;
            let leading = (size * format.leading.max(0.9)).max(size * 0.9);
            let indent = format.indent.max(0.0) * scale;
            let right_indent = format.right_indent.max(0.0) * scale;
            let width = (frame.content_width() - indent - right_indent).max(18.0);
            let fallback = doc_sheet
                .style("action")
                .map(|style| style.format.font.clone())
                .filter(|font| !font.trim().is_empty())
                .unwrap_or_else(|| fallback_font.clone());
            let face = Face::from_style(format, &fallback)
                .with_marks(format.bold, format.italic)
                .with_decoration(format.underline, format.strikethrough);
            let mut chars = Vec::new();
            push_text(&mut chars, &text, face);
            let lines = wrap_chars(&chars, width, size);
            if lines.iter().all(|line| line.is_empty()) {
                continue;
            }

            let pad = format.border_padding.max(0.0) * scale;
            let before = format.before.max(0.0) * scale + if format.border_top { pad } else { 0.0 };
            let after = format.after.max(0.0) * scale + if format.border_bottom { pad } else { 0.0 };
            let needed = before + lines.len() as f32 * leading;
            let widowed_cue = block.kind == ElementKind::Character
                && flow.cursor + needed + leading * 2.0
                    > frame.height - frame.bottom
                && !flow.current.items.is_empty();
            if widowed_cue || (flow.cursor + needed > frame.height - frame.bottom
                && !flow.current.items.is_empty())
            {
                flow.page_break();
            }

            // Scene numbers lengthen the printed text but are not in the
            // paragraph; the offset into the paragraph leaves them out.
            let lead = text.chars().count().saturating_sub(block.text.chars().count());
            let mut offset = 0usize;
            let mut open_box: Option<BoxRun> = None;
            for (line_index, line) in lines.iter().enumerate() {
                flow.line = Some(LineSource {
                    paragraph: *paragraph_index,
                    offset: offset.saturating_sub(lead),
                    line: line_index,
                    lines: lines.len(),
                });
                offset += line.len() + 1;
                let line_width = chars_width(line, size);
                let first = line_index == 0;
                let first_indent = if first {
                    format.first_line_indent.max(0.0) * scale
                } else {
                    0.0
                };
                let left = frame.left + indent + first_indent;
                let available = (width - first_indent).max(8.0);
                // `FADE IN:` opens a script flush left; every other transition
                // is a right-hand cue. The text is the writer's own block; only
                // its alignment is chosen here.
                let fade_in = opens_script(block.kind, &text);
                let x = match format.align {
                    Alignment::Right if !fade_in => left + (available - line_width).max(0.0),
                    Alignment::Center if !fade_in => {
                        left + (available - line_width).max(0.0) * 0.5
                    }
                    _ => left,
                };
                flow.text_line(
                    line,
                    x,
                    size,
                    leading,
                    if first { before } else { 0.0 },
                );
                flow.box_line(&mut open_box, format, scale, leading, indent, width);
            }
            if let Some(done) = open_box {
                flow.add_box(done, format, scale, true);
            }
            flow.line = None;
            flow.space(after);
        }
        flow.doc = None;

        sections.push(PdfLayoutSection {
            label: doc.display_title(),
            doc_id: Some(doc.id.clone()),
            start_page: start,
            page_count: flow.page_index() - start,
        });
    }

    let mut pages = flow.finish();

    let first_number = settings.header_footer.start_number;
    if settings.header_footer.page_numbers {
        let face = title_face;
        // The title page is unnumbered, and the first page of the script is
        // page 1, not page 2.
        let title_pages = usize::from(settings.include_title_page);
        let number_size = 12.0 * scale;
        let baseline = (frame.top - 24.0 * scale).max(10.0);
        for (index, page) in pages.iter_mut().skip(title_pages).enumerate() {
            let number = settings
                .header_footer
                .number_format
                .format(first_number + index as u32);
            let text = format!("{}.", number);
            let width = text_width(&text, face, number_size);
            page.items.push(PdfText {
                x: frame.width - frame.right - width,
                baseline,
                size: number_size,
                segments: vec![PdfSegment { text, face }],
                source: None,
            });
        }
    }

    PdfLayout {
        width,
        height,
        pages,
        sections,
    }
}

/// Two speakers set side by side: the left one in the left half of the measure,
/// the one speaking with them in the right half, starting on the same line. The
/// pair stays on one page; if it would not fit even on a page of its own it
/// is left to the ordinary one-after-the-other layout (returns false).
#[allow(clippy::too_many_arguments)]
fn flow_dual_dialogue(
    flow: &mut Flow,
    frame: &Frame,
    scale: f32,
    left: &[(usize, Block)],
    right: &[(usize, Block)],
    doc_sheet: &portmanteau_core::StyleSheet,
    project: &Project,
    settings: &ExportSettings,
    fallback_font: &str,
) -> bool {
    struct Row {
        lines: Vec<Vec<StyledChar>>,
        size: f32,
        leading: f32,
        before: f32,
        after: f32,
        x: f32,
        paragraph: usize,
        offsets: Vec<usize>,
    }
    let gap = 18.0 * scale;
    let column = ((frame.content_width() - gap) / 2.0).max(40.0);
    let columns = [frame.left, frame.left + column + gap];
    let build = |blocks: &[(usize, Block)], x0: f32| -> Vec<Row> {
        let mut rows = Vec::new();
        for (paragraph, block) in blocks {
            let format = doc_sheet
                .style(style_id_for(block.kind))
                .map(|style| project.paragraph_format_for(style, &settings.styles))
                .unwrap_or_else(|| settings.styles.style_for_kind(block.kind).clone());
            let text = if format.uppercase { block.text.to_uppercase() } else { block.text.clone() };
            let size = format.size.max(7.0) * scale;
            // Each half is a narrow column: a cue and a parenthetical are set in a
            // little from its left edge, the speech runs the full column.
            let indent = match block.kind {
                ElementKind::Character => column * 0.18,
                ElementKind::Parenthetical => column * 0.09,
                _ => 0.0,
            };
            let width = (column - indent).max(18.0);
            let font = doc_sheet
                .style("action")
                .map(|style| style.format.font.clone())
                .filter(|font| !font.trim().is_empty())
                .unwrap_or_else(|| fallback_font.to_string());
            let face = Face::from_style(&format, &font)
                .with_marks(format.bold, format.italic)
                .with_decoration(format.underline, format.strikethrough);
            let mut chars = Vec::new();
            push_text(&mut chars, &text, face);
            let lines = wrap_chars(&chars, width, size);
            if lines.iter().all(|line| line.is_empty()) {
                continue;
            }
            let mut offsets = Vec::new();
            let mut offset = 0usize;
            for line in &lines {
                offsets.push(offset);
                offset += line.len() + 1;
            }
            rows.push(Row {
                lines,
                size,
                leading: (size * format.leading.max(0.9)).max(size * 0.9),
                before: format.before.max(0.0) * scale,
                after: format.after.max(0.0) * scale,
                x: x0 + indent,
                paragraph: *paragraph,
                offsets,
            });
        }
        rows
    };
    let sides = [build(left, columns[0]), build(right, columns[1])];
    let height = |rows: &Vec<Row>| -> f32 {
        rows.iter()
            .enumerate()
            .map(|(i, row)| (if i == 0 { 0.0 } else { row.before }) + row.lines.len() as f32 * row.leading + row.after)
            .sum()
    };
    let needed = height(&sides[0]).max(height(&sides[1]));
    let room = frame.height - frame.top - frame.bottom;
    if needed > room {
        return false;
    }
    // The space a cue has above it, unless it opens the page.
    let lead = sides.iter().filter_map(|rows| rows.first()).map(|row| row.before).fold(0.0, f32::max);
    if flow.cursor + lead + needed > frame.height - frame.bottom && !flow.current.items.is_empty() {
        flow.page_break();
    }
    if !flow.current.is_blank() {
        flow.space(lead);
    }
    let start = flow.cursor;
    let mut end = start;
    for rows in &sides {
        flow.cursor = start;
        for (i, row) in rows.iter().enumerate() {
            for (n, line) in row.lines.iter().enumerate() {
                flow.line = Some(LineSource {
                    paragraph: row.paragraph,
                    offset: row.offsets[n],
                    line: n,
                    lines: row.lines.len(),
                });
                flow.text_line(line, row.x, row.size, row.leading, if n == 0 && i > 0 { row.before } else { 0.0 });
            }
            flow.line = None;
            flow.space(row.after);
        }
        end = end.max(flow.cursor);
    }
    flow.cursor = end;
    true
}

fn style_id_for(kind: ElementKind) -> &'static str {
    portmanteau_core::rich_text::script_style_id(kind)
}

fn script_title_page(
    project: &Project,
    settings: &ExportSettings,
    frame: &Frame,
    face: Face,
) -> PdfPageLayout {
    let mut items = Vec::new();
    // The same lines every writer reads (`script_title`); the PDF places them
    // by baseline. The title and credit flow down from the top margin; the
    // contact and draft lines stack upward from the foot of the page.
    let mut top = frame.top;
    let lines = script_cover_lines(project, settings);
    let mut foot = frame.height - frame.bottom - 6.0;
    let place = |line: &ScriptTitleLine, baseline: f32| {
        let size = line.style.size;
        let width = text_width(&line.text, face, size);
        let available = frame.content_width();
        let x = match line.style.align {
            Alignment::Center => frame.left + (available - width).max(0.0) * 0.5,
            Alignment::Right => frame.left + (available - width).max(0.0),
            Alignment::Left | Alignment::Justify => frame.left,
        };
        PdfText {
            x,
            baseline,
            size,
            segments: vec![PdfSegment {
                text: line.text.clone(),
                face,
            }],
                source: None,
            }
    };
    for line in lines.iter().filter(|line| !line.role.is_footer()) {
        top += line.style.before;
        items.push(place(line, top + ascent_pt(line.style.size)));
        top += line.style.size * line.style.leading;
    }
    for line in lines.iter().rev().filter(|line| line.role.is_footer()) {
        items.push(place(line, foot));
        // A blank line above the draft line is part of its `before`.
        foot -= line.style.size * line.style.leading
            + if line.role == TitleRole::Draft { line.style.before } else { 0.0 };
    }
    PdfPageLayout { items, jumps: Vec::new(), images: Vec::new(), boxes: Vec::new() }
}

pub(crate) fn wrap_plain(text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= max_chars {
            line.push(' ');
            line.push_str(word);
        } else {
            out.push(std::mem::take(&mut line));
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

// ---------------------------------------------------------------------------
// Prose
// ---------------------------------------------------------------------------

fn prose_frame(project: &Project, settings: &ExportSettings) -> Frame {
    let (width, height) = paper_pt(settings);
    let margins = page_margins(project, settings);
    Frame {
        width,
        height,
        left: margins.left,
        right: margins.right,
        top: margins.top,
        bottom: margins.bottom,
    }
}

fn prose_layout(project: &Project, settings: &ExportSettings, counter: Option<&SectionCounter>) -> PdfLayout {
    let frame = prose_frame(project, settings);
    let body = settings.styles.body.clone();
    let body_size = body.size.max(8.0);
    let body_face = Face::from_style(&body, &settings.font);
    let mut pages: Vec<PdfPageLayout> = Vec::new();
    let mut sections: Vec<PdfLayoutSection> = Vec::new();

    if settings.include_title_page {
        pages.push(prose_title_page(project, settings, &frame));
        sections.push(PdfLayoutSection {
            label: "Title page".into(),
            doc_id: None,
            start_page: 0,
            page_count: 1,
        });
    }

    let mut flow = Flow::with_pages(frame, pages);
    flow.asset_root = settings.asset_root.clone();
    let contents_pages = if settings.include_toc {
        contents_page_count(settings, &frame, contents_entries(project, settings).len())
    } else {
        0
    };
    flow.parity_shift = contents_pages;
    // Footnotes are set a little smaller than the body text.
    flow.note_face = Some((body_face, (body_size * 0.85).max(7.0)));
    let mut headings: Vec<(String, usize)> = Vec::new();

    for doc in front_matter(project, settings) {
        flow.page_break();
        let start = flow.here();
        let set = |flow: &mut Flow| {
            if !doc.heading_title().is_empty() {
                flow_chapter_heading(flow, doc.heading_title(), &settings.styles.chapter_heading, &body, &settings.font);
            }
            flow.doc = Some(doc.id.as_str().into());
            flow.note_number = 0;
            for group in prose_groups(project, doc, settings) {
                flow_prose_group(flow, &group, &body, &settings.font);
            }
            flow.doc = None;
        };
        match counter {
            Some(counter) => counter.flow(&mut flow, doc, doc.heading_title(), set),
            None => set(&mut flow),
        }
        sections.push(PdfLayoutSection {
            label: doc.display_title(),
            doc_id: Some(doc.id.clone()),
            start_page: start,
            page_count: flow.page_index() - start,
        });
    }

    let compiled = manuscript_sections(project, settings);
    let listed = contents_items(&compiled, settings);
    for (index, section) in compiled.iter().enumerate() {
        if settings.chapters_start_right {
            flow.page_break_to_right();
        } else {
            flow.page_break();
        }
        let start = flow.here();
        let title = section_title(&compiled, index, settings);
        if let Some((_, label)) = listed.iter().find(|(i, _)| *i == index) {
            headings.push((label.clone(), start));
        }
        let set = |flow: &mut Flow| {
            if !title.is_empty() {
                flow_chapter_heading(
                    flow,
                    &title,
                    &settings.styles.chapter_heading,
                    &body,
                    &settings.font,
                );
            }
            if settings.include_synopsis && !section.doc.synopsis.is_empty() {
                let mut format = body.clone();
                format.size = (body_size - 1.0).max(7.0);
                format.first_line_indent = 0.0;
                format.italic = true;
                flow_wrapped_text(
                    flow,
                    &format!("Synopsis · {}", section.doc.synopsis.plain_text()),
                    &format,
                    &settings.font,
                );
                flow.space(format.after.max(6.0));
            }
            flow.doc = Some(section.doc.id.as_str().into());
            flow.note_number = 0;
            for group in prose_groups(project, section.doc, settings) {
                flow_prose_group(flow, &group, &body, &settings.font);
            }
            flow.doc = None;
            if settings.include_notes && !section.doc.notes.is_empty() {
                let mut format = body.clone();
                format.size = (body_size - 1.0).max(7.0);
                format.first_line_indent = 0.0;
                format.italic = true;
                flow_wrapped_text(
                    flow,
                    &format!("Author's note · {}", section.doc.notes.plain_text()),
                    &format,
                    &settings.font,
                );
            }
        };
        match counter {
            Some(counter) => counter.flow(&mut flow, section.doc, &title, set),
            None => set(&mut flow),
        }
        sections.push(PdfLayoutSection {
            label: section.heading.clone(),
            doc_id: Some(section.doc.id.clone()),
            start_page: start,
            page_count: flow.page_index() - start,
        });
    }

    for doc in back_matter(project, settings) {
        flow.page_break();
        let start = flow.here();
        let set = |flow: &mut Flow| {
            if !doc.heading_title().is_empty() {
                flow_chapter_heading(flow, doc.heading_title(), &settings.styles.chapter_heading, &body, &settings.font);
            }
            flow.doc = Some(doc.id.as_str().into());
            flow.note_number = 0;
            for group in prose_groups(project, doc, settings) {
                flow_prose_group(flow, &group, &body, &settings.font);
            }
            flow.doc = None;
        };
        match counter {
            Some(counter) => counter.flow(&mut flow, doc, doc.heading_title(), set),
            None => set(&mut flow),
        }
        sections.push(PdfLayoutSection {
            label: doc.display_title(),
            doc_id: Some(doc.id.clone()),
            start_page: start,
            page_count: flow.page_index() - start,
        });
    }

    let mut pages = flow.finish();

    // Contents needs the real page numbers, so it goes in as an empty page
    // first (everything after it moves one page later) and is filled once the
    // numbers are known.
    let mut contents_at = None;
    if settings.include_toc && !headings.is_empty() {
        let after_title = usize::from(settings.include_title_page && !pages.is_empty());
        // After the front-matter document the writer chose, when it is compiled.
        let after_doc = settings.toc_after.as_deref().and_then(|id| {
            sections
                .iter()
                .find(|section| section.doc_id.as_deref() == Some(id))
                .filter(|_| front_matter(project, settings).iter().any(|doc| doc.id == id))
                .map(|section| section.start_page + section.page_count)
        });
        let insert_at = after_doc.unwrap_or(after_title).max(after_title).min(pages.len());
        for _ in 0..contents_pages {
            pages.insert(insert_at, PdfPageLayout::default());
        }
        for section in &mut sections {
            if section.start_page >= insert_at {
                section.start_page += contents_pages;
            }
        }
        sections.insert(
            insert_at.min(sections.len()),
            PdfLayoutSection {
                label: "Contents".into(),
                doc_id: None,
                start_page: insert_at,
                page_count: contents_pages,
            },
        );
        contents_at = Some(insert_at);
    }

    let infos = page_infos(project, settings, &sections, pages.len());
    let labels = page_labels(settings, &infos);
    if let Some(at) = contents_at {
        for (offset, toc) in prose_contents_page(settings, &frame, &headings, &labels, contents_pages)
            .into_iter()
            .enumerate()
        {
            pages[at + offset] = toc;
        }
    }

    apply_prose_furniture(project, settings, &frame, &mut pages, &infos, &labels, body_face);

    PdfLayout {
        width: frame.width,
        height: frame.height,
        pages,
        sections,
    }
}

fn prose_title_page(
    project: &Project,
    settings: &ExportSettings,
    frame: &Frame,
) -> PdfPageLayout {
    let styles = &settings.styles;
    let mut items = Vec::new();
    let mut y = frame.height * TITLE_PAGE_DROP;

    let title_style = &styles.title_page_title;
    let title_size = title_style.size.max(8.0);
    let title_face = Face::from_style(title_style, &settings.font).with_marks(true, false);
    for line in wrap_measured(project.title.trim(), title_face, title_size, frame.content_width()) {
        push_aligned(&mut items, frame, &line, title_size, y, title_face, title_style.align);
        y += (title_size * title_style.leading.max(1.0)).max(12.0);
    }
    y += title_style.after.max(0.0);

    if !project.subtitle.trim().is_empty() {
        let style = &styles.title_page_subtitle;
        let size = style.size.max(8.0);
        let face = Face::from_style(style, &settings.font);
        for line in wrap_measured(project.subtitle.trim(), face, size, frame.content_width()) {
            push_aligned(&mut items, frame, &line, size, y, face, style.align);
            y += (size * style.leading.max(1.1)).max(10.0);
        }
        y += style.after.max(0.0);
    }

    let style = &styles.title_page_author;
    let size = style.size.max(8.0);
    let face = Face::from_style(style, &settings.font);
    if !project.author.trim().is_empty() {
        let byline = format!("by {}", project.author.trim());
        push_aligned(&mut items, frame, &byline, size, y.max(frame.height * 0.58), face, style.align);
    }

    let footer = if project.genre.trim().is_empty() {
        chrono::Local::now().format("%Y").to_string()
    } else {
        format!("{} · {}", project.genre.trim(), chrono::Local::now().format("%Y"))
    };
    push_aligned(
        &mut items,
        frame,
        &footer,
        9.0,
        frame.height - 42.0,
        Face::new(Family::Serif, false, false),
        Alignment::Center,
    );
    // The writer's contact lines sit above the footer, last line lowest.
    let contact = crate::contact_lines(project);
    for (n, line) in contact.iter().enumerate() {
        let from_bottom = (contact.len() - n) as f32 * 12.0;
        push_aligned(
            &mut items,
            frame,
            line,
            9.0,
            frame.height - 42.0 - 6.0 - from_bottom,
            Face::new(Family::Serif, false, false),
            Alignment::Center,
        );
    }

    PdfPageLayout { items, jumps: Vec::new(), images: Vec::new(), boxes: Vec::new() }
}

/// Greedy line breaking by measured width, so a larger title size wraps
/// earlier instead of running off the page.
fn wrap_measured(text: &str, face: Face, size: f32, width: f32) -> Vec<String> {
    let mut chars = Vec::new();
    push_text(&mut chars, text, face);
    wrap_chars(&chars, width, size)
        .into_iter()
        .map(|line| line.iter().map(|styled| styled.c).collect::<String>())
        .collect()
}

fn push_aligned(
    items: &mut Vec<PdfText>,
    frame: &Frame,
    text: &str,
    size: f32,
    baseline: f32,
    face: Face,
    align: Alignment,
) {
    if text.trim().is_empty() {
        return;
    }
    let spare = (frame.content_width() - text_width(text, face, size)).max(0.0);
    let offset = match align {
        Alignment::Center => spare * 0.5,
        Alignment::Right => spare,
        Alignment::Left | Alignment::Justify => 0.0,
    };
    items.push(PdfText {
        x: frame.left + offset,
        baseline,
        size,
        segments: vec![PdfSegment {
            text: text.to_string(),
            face,
        }],
                source: None,
            });
}

fn flow_chapter_heading(
    flow: &mut Flow,
    title: &str,
    style: &ElementStyle,
    body: &ElementStyle,
    fallback_font: &str,
) {
    let _ = body;
    let size = style.size.max(8.0);
    let face = Face::from_style(style, fallback_font)
        .with_marks(style.bold, style.italic)
        .with_decoration(style.underline, style.strikethrough);
    let title = &if style.uppercase { title.to_uppercase() } else { title.to_owned() };
    let leading = (size * style.leading.max(1.0)).max(size + 2.0);
    let indent = style.indent.max(0.0);
    let right_indent = style.right_indent.max(0.0);
    let width = (flow.frame.content_width() - indent - right_indent).max(24.0);
    let mut chars = Vec::new();
    push_text(&mut chars, title, face);
    let lines = wrap_chars(&chars, width, size);
    let pad = style.border_padding.max(0.0);
    let before = style.before.max(0.0) + if style.border_top { pad } else { 0.0 };
    let after = style.after.max(0.0) + if style.border_bottom { pad } else { 0.0 };
    let needed = before + lines.len() as f32 * leading;
    flow.ensure(needed);
    // A chapter opener keeps its space above even at the top of a page: that
    // drop is how a book sinks its chapter heads.
    let sink = if flow.current.is_blank() { before } else { 0.0 };
    flow.cursor += sink;
    let mut open_box: Option<BoxRun> = None;
    for (index, line) in lines.iter().enumerate() {
        let line_width = chars_width(line, size);
        let left = flow.frame.left + indent;
        let first_line = if index == 0 { style.first_line_indent.max(0.0) } else { 0.0 };
        let x = match style.align {
            Alignment::Right => left + (width - line_width).max(0.0),
            Alignment::Center => left + (width - line_width).max(0.0) * 0.5,
            Alignment::Left | Alignment::Justify => left + first_line,
        };
        flow.text_line(
            line,
            x,
            size,
            leading,
            if index == 0 && sink == 0.0 { before } else { 0.0 },
        );
        flow.box_line(&mut open_box, style, 1.0, leading, indent, width);
    }
    if let Some(done) = open_box {
        flow.add_box(done, style, 1.0, true);
    }
    flow.space(after);
}

/// A paragraph, or a pair set in two columns side by side.
fn flow_prose_group(flow: &mut Flow, group: &Prose, body: &ElementStyle, fallback_font: &str) {
    let (a, b) = match group {
        Prose::One(a) => return flow_prose_paragraph(flow, a, body, fallback_font),
        Prose::Pair(a, b) => (a, b),
    };
    const GAP: f32 = 18.0;
    let full = flow.frame;
    let column = ((full.content_width() - GAP) / 2.0).max(24.0);
    let page = flow.pages.len();
    let top = flow.cursor;
    flow.frame.right = full.right + column + GAP;
    flow_prose_paragraph(flow, a, body, fallback_font);
    flow.frame = full;
    if flow.pages.len() != page {
        // The left column ran onto another page: keep the pair apart instead.
        return flow_prose_paragraph(flow, b, body, fallback_font);
    }
    let left_end = flow.cursor;
    flow.cursor = top;
    flow.frame.left = full.left + column + GAP;
    flow_prose_paragraph(flow, b, body, fallback_font);
    flow.frame = full;
    if flow.pages.len() == page {
        flow.cursor = flow.cursor.max(left_end);
    }
}

fn flow_prose_paragraph(
    flow: &mut Flow,
    paragraph: &ProseParagraph,
    body: &ElementStyle,
    fallback_font: &str,
) {
    if paragraph.float_caption {
        return;
    }
    let format = &paragraph.format;
    let size = format.size.max(7.0);
    let fallback = if format.font.trim().is_empty() {
        if body.font.trim().is_empty() {
            fallback_font
        } else {
            body.font.as_str()
        }
    } else {
        format.font.as_str()
    };
    let base = Face::from_style(format, fallback);
    if let Some(image) = paragraph.standalone_image() {
        if let Some(picture) = load_picture(flow.asset_root.as_deref(), &image.asset_id) {
            let indent = format.indent.max(0.0);
            let available = (flow.frame.content_width() - indent - format.right_indent.max(0.0)).max(24.0);
            let max_height = (flow.frame.height - flow.frame.top - flow.frame.bottom).max(24.0);
            let left = flow.frame.left + indent;
            if image.wrap && image.align != PictureAlign::Center {
                flow_wrapped_picture(flow, image, picture, format, base, left, available, max_height);
                return;
            }
            let dimensions = picture_size_pt(image, &picture, available, max_height);
            let align = match image.align {
                PictureAlign::Left => Alignment::Left,
                PictureAlign::Center => Alignment::Center,
                PictureAlign::Right => Alignment::Right,
            };
            let caption_room = if paragraph.captioned { size * 0.9 * 1.3 + 4.0 } else { 0.0 };
            flow.picture(image, picture, dimensions, left, available, align, format.before.max(8.0), caption_room);
            flow.space(if paragraph.captioned { 2.0 } else { format.after.max(8.0) });
            return;
        }
    }
    let mut chars = Vec::new();
    for item in &paragraph.content {
        match item {
            InlineContent::Text(run) => {
                let bold = format.bold || run.marks.contains(&InlineMark::Bold);
                let italic = format.italic || run.marks.contains(&InlineMark::Italic);
                let face = base.with_marks(bold, italic).with_decoration(
                    format.underline || run.marks.contains(&InlineMark::Underline),
                    format.strikethrough || run.marks.contains(&InlineMark::Strikethrough)
                ).with_highlight(run.marks.contains(&InlineMark::Highlight));
                // A web link is underlined and clickable in the PDF.
                let face = match run.link.as_deref().and_then(crate::export_href) {
                    Some(url) => face.with_decoration(true, false).with_link(link_id(&url)),
                    None => face,
                };
                push_text(&mut chars, &paragraph.transform(&run.text), face);
            }
            InlineContent::Note(note) => {
                // The marker is a superscript number; the note itself is set
                // at the foot of whichever page the marker lands on.
                flow.note_number += 1;
                let number = crate::superscript(flow.note_number);
                let text = format!("{number} {}", note.text().replace('\n', " "));
                push_text(&mut chars, &number, base.with_note(note_id(&text)));
            }
            InlineContent::HardBreak => push_text(&mut chars, "\n", base),
            InlineContent::Image(image) if image.alt_text.is_empty() => {
                push_text(&mut chars, "[Image]", base)
            }
            InlineContent::Image(image) => {
                push_text(
                    &mut chars,
                    &format!("[Image: {}]", paragraph.transform(&image.alt_text)),
                    base,
                );
            }
        }
    }
    if chars.iter().all(|styled| styled.c.is_whitespace()) {
        return;
    }

    let leading = (size * format.leading.max(0.9)).max(size + 2.0);
    // A drop cap: the first letter is set large beside the first three lines.
    let mut cap: Option<(StyledChar, f32, f32)> = None;
    if format.drop_cap && !chars.is_empty() && !chars[0].c.is_whitespace() {
        let letter = chars.remove(0);
        let cap_size = (2.0 * leading + 0.7 * size) / 0.7;
        let cap_width = text_width(&letter.c.to_string(), letter.face, cap_size) + 3.0;
        cap = Some((letter, cap_size, cap_width));
        flow.ensure(format.before.max(0.0) + 3.0 * leading);
    }
    let cap_room = |i: usize| match &cap {
        Some((_, _, w)) if i < 3 => *w,
        _ => 0.0,
    };
    let indent = format.indent.max(0.0);
    let right_indent = format.right_indent.max(0.0);
    let width = (flow.frame.content_width() - indent - right_indent).max(24.0);
    let first_indent = format.first_line_indent.max(0.0);
    // A ruled top or bottom takes its own room above or below the text.
    let pad = format.border_padding.max(0.0);
    let before = format.before.max(0.0) + if format.border_top { pad } else { 0.0 };
    let after = format.after.max(0.0) + if format.border_bottom { pad } else { 0.0 };
    let first_extra = first_indent.min(width * 0.5);
    let start_y = flow.cursor + if flow.current.is_blank() { 0.0 } else { before };
    let lines = {
        let flow = &*flow;
        wrap_chars_with(&chars, size, |i| {
            let taken = flow
                .float_at(start_y + i as f32 * leading)
                .map_or(0.0, |(_, taken)| taken);
            width - if i == 0 { first_extra } else { 0.0 } - taken - cap_room(i)
        })
    };

    let mut offset = 0usize;
    let mut open_box: Option<BoxRun> = None;
    for (index, line) in lines.iter().enumerate() {
        flow.line = paragraph.index.map(|paragraph| LineSource {
            paragraph,
            offset,
            line: index,
            lines: lines.len(),
        });
        offset += line.len() + 1;
        let first = index == 0;
        let line_width = chars_width(line, size);
        let extra = if first && cap.is_none() { first_indent } else { 0.0 } + cap_room(index);
        let gap_before = if first { before } else { 0.0 };
        // Beside a wrapped picture the line gives up that side of the measure.
        let line_top = flow.cursor + if flow.current.is_blank() { 0.0 } else { gap_before };
        let (side_left, side_taken) = match flow.float_at(line_top) {
            Some((on_left, taken)) => (if on_left { taken } else { 0.0 }, taken),
            None => (0.0, 0.0),
        };
        let left = flow.frame.left + indent + extra + side_left;
        let available = (width - extra - side_taken).max(8.0);
        let x = match format.align {
            Alignment::Right => left + (available - line_width).max(0.0),
            Alignment::Center => left + (available - line_width).max(0.0) * 0.5,
            Alignment::Left | Alignment::Justify => left,
        };
        // The last line of a justified paragraph stays ragged, as in print.
        if format.align == Alignment::Justify && index + 1 < lines.len() {
            flow.text_line_justified(line, left, available, size, leading, gap_before);
        } else {
            flow.text_line(line, x, size, leading, gap_before);
        }
        if let (0, Some((letter, cap_size, _))) = (index, &cap) {
            let first_baseline = flow.cursor - leading + size * 0.80;
            flow.current.items.push(PdfText {
                x: flow.frame.left + indent,
                baseline: first_baseline + 2.0 * leading,
                size: *cap_size,
                segments: vec![PdfSegment { text: letter.c.to_string(), face: letter.face }],
                source: None,
            });
        }
        flow.box_line(&mut open_box, format, 1.0, leading, indent + side_left, width - side_taken);
    }
    // A short paragraph still leaves room for the rest of its drop cap.
    if cap.is_some() {
        flow.cursor += 3usize.saturating_sub(lines.len()) as f32 * leading;
    }
    if let Some(mut done) = open_box {
        // …and its box goes round the whole cap.
        if done.page == flow.pages.len() {
            done.bottom = done.bottom.max(flow.cursor);
        }
        flow.add_box(done, format, 1.0, true);
    }
    flow.line = None;
    flow.space(after);
}

/// A picture pinned to the left or right edge of the measure with the text
/// running on beside it (and below it, once past its bottom edge). The caption
/// sits under the picture, inside the picture's own width.
#[allow(clippy::too_many_arguments)]
fn flow_wrapped_picture(
    flow: &mut Flow,
    image: &ImageObject,
    picture: std::sync::Arc<LoadedPicture>,
    format: &ElementStyle,
    base: Face,
    left: f32,
    available: f32,
    max_height: f32,
) {
    let pad = image.padding.max(0.0);
    // Never more than 60% of the measure, so there is always room for text.
    let (width, height) = picture_size_pt(image, &picture, available * 0.6, max_height * 0.8);
    let size = format.size.max(7.0);
    let caption_size = (size * 0.9).max(7.0);
    let caption_leading = caption_size * 1.3;
    let mut caption_lines = Vec::new();
    if !image.caption.trim().is_empty() {
        let mut chars = Vec::new();
        push_text(&mut chars, image.caption.trim(), base.with_marks(false, true));
        caption_lines = wrap_chars(&chars, width, caption_size);
    }
    let caption_height = if caption_lines.is_empty() {
        0.0
    } else {
        2.0 + caption_lines.len() as f32 * caption_leading
    };
    // Two floats never share a line: the second starts below the first.
    if let Some(f) = flow.float.filter(|f| f.page == flow.pages.len()) {
        flow.cursor = flow.cursor.max(f.bottom);
    }
    let gap = if flow.current.is_blank() { 0.0 } else { format.before.max(4.0) };
    flow.ensure(gap + height + caption_height);
    flow.cursor += gap;
    let top = flow.cursor;
    let on_left = image.align == PictureAlign::Left;
    let x = if on_left { left } else { left + available - width };
    flow.current.images.push(PdfImage {
        x,
        y: top,
        width,
        height,
        picture,
        asset_id: image.asset_id.clone(),
    });
    flow.cursor = top + height + 2.0;
    for line in &caption_lines {
        let line_width = chars_width(line, caption_size);
        flow.text_line(line, x + (width - line_width).max(0.0) * 0.5, caption_size, caption_leading, 0.0);
    }
    flow.cursor = top;
    flow.float = Some(FloatBox {
        page: flow.pages.len(),
        on_left,
        taken: width + pad,
        bottom: top + height + caption_height + pad,
    });
}

fn flow_wrapped_text(
    flow: &mut Flow,
    text: &str,
    format: &ElementStyle,
    fallback_font: &str,
) {
    let paragraph = ProseParagraph {
        format: format.clone(),
        content: vec![InlineContent::Text(portmanteau_core::TextRun::plain(text))],
        heading: false,
        uppercase: false,
        index: None,
        captioned: false,
        float_caption: false,
        note: None,
        parallel: false,
    };
    flow_prose_paragraph(flow, &paragraph, format, fallback_font);
}

fn prose_contents_page(
    settings: &ExportSettings,
    frame: &Frame,
    headings: &[(String, usize)],
    labels: &[String],
    page_count: usize,
) -> Vec<PdfPageLayout> {
    let body = &settings.styles.body;
    let size = body.size.max(8.0);
    let face = Face::from_style(body, &settings.font);
    let heading_face = Face::new(face.family, true, face.italic);
    let mut items = Vec::new();
    let heading_size = size + 6.0;
    items.push(PdfText {
        x: frame.left,
        baseline: frame.top + 20.0,
        size: heading_size,
        segments: vec![PdfSegment {
            text: settings.toc_heading().to_owned(),
            face: heading_face,
        }],
                source: None,
            });

    let step = (size * 1.8).max(14.0);
    let (first_y, later_y) = contents_page_starts(frame);
    let limit = frame.height - frame.bottom;
    let mut pages: Vec<(Vec<PdfText>, Vec<PdfJump>)> = Vec::new();
    let mut jumps: Vec<PdfJump> = Vec::new();
    let mut y = first_y;
    for (title, start) in headings {
        if y > limit {
            // The list goes on to a further contents page.
            pages.push((std::mem::take(&mut items), std::mem::take(&mut jumps)));
            y = later_y;
        }
        // The whole row is a link to the entry's first page.
        jumps.push(PdfJump {
            x: frame.left,
            y: y - size * 0.9,
            width: frame.content_width(),
            height: size * 1.3,
            page: *start + page_count,
        });
        // The contents pages are inserted before the first heading, so every
        // heading moves later by their number. Physical pages count from the
        // start number, exactly as the footer does. Headings were noted
        // before the contents pages were inserted.
        let number = if settings.toc_page_numbers {
            labels.get(*start + page_count).cloned().unwrap_or_default()
        } else {
            String::new()
        };
        let number_width = text_width(&number, face, size);
        let max_title = (frame.content_width() - number_width - 18.0).max(40.0);
        let mut chars = Vec::new();
        push_text(&mut chars, title, face);
        let mut lines = wrap_chars(&chars, max_title, size);
        lines.truncate(1);
        let mut title_end = frame.left;
        if let Some(line) = lines.first() {
            title_end += chars_width(line, size);
            items.push(PdfText {
                x: frame.left,
                baseline: y,
                size,
                segments: segments(line),
                source: None,
            });
        }
        if !number.is_empty() {
            let number_x = frame.width - frame.right - number_width;
            if settings.toc_leaders {
                // A row of dots from just after the title to just before the number.
                let dot = ". ";
                let dot_width = text_width(dot, face, size);
                let room = number_x - 6.0 - (title_end + 6.0);
                let count = (room / dot_width).floor() as usize;
                if count >= 2 {
                    items.push(PdfText {
                        x: number_x - 6.0 - count as f32 * dot_width,
                        baseline: y,
                        size,
                        segments: vec![PdfSegment { text: dot.repeat(count), face }],
                        source: None,
                    });
                }
            }
            items.push(PdfText {
                x: number_x,
                baseline: y,
                size,
                segments: vec![PdfSegment { text: number, face }],
                source: None,
            });
        }
        y += step;
    }
    pages.push((items, jumps));
    pages
        .into_iter()
        .map(|(items, jumps)| PdfPageLayout { items, jumps, images: Vec::new(), boxes: Vec::new() })
        .collect()
}

/// Where the first baseline of the first contents page (below the heading)
/// and of each further page falls.
fn contents_page_starts(frame: &Frame) -> (f32, f32) {
    (frame.top + 56.0, frame.top + 20.0)
}

/// How many pages a Contents list of `entries` lines needs.
fn contents_page_count(settings: &ExportSettings, frame: &Frame, entries: usize) -> usize {
    if entries == 0 {
        return 0;
    }
    let size = settings.styles.body.size.max(8.0);
    let step = (size * 1.8).max(14.0);
    let (first_y, later_y) = contents_page_starts(frame);
    let limit = frame.height - frame.bottom;
    let fits = |from: f32| (((limit - from) / step).floor().max(0.0) as usize) + 1;
    let first = fits(first_y);
    if entries <= first {
        return 1;
    }
    1 + (entries - first).div_ceil(fits(later_y).max(1))
}

/// Which region of the book a page belongs to, and what it is, so headers
/// and footers can follow it.
#[derive(Clone, Debug, Default)]
struct PageInfo {
    /// `None` for the title page, which never carries furniture.
    region: Option<Region>,
    first_of_region: bool,
    /// A page where a chapter (or front or back matter document) opens.
    chapter_opener: bool,
    chapter: String,
    chapter_number: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Region {
    Front,
    Body,
    Back,
}

fn page_infos(
    project: &Project,
    settings: &ExportSettings,
    sections: &[PdfLayoutSection],
    page_count: usize,
) -> Vec<PageInfo> {
    let mut infos = vec![PageInfo::default(); page_count];
    let mut chapter = 0usize;
    for section in sections {
        let region = match &section.doc_id {
            Some(id) => match project.document(id).map(|d| d.kind) {
                Some(DocKind::FrontMatter) => Region::Front,
                Some(DocKind::BackMatter) => Region::Back,
                _ => Region::Body,
            },
            // The generated title page is page one; the contents follows it.
            None if settings.include_title_page && section.start_page == 0 => continue,
            None => Region::Front,
        };
        if region == Region::Body
            && section
                .doc_id
                .as_ref()
                .and_then(|id| project.document(id))
                .is_some_and(|d| d.kind == DocKind::Chapter)
        {
            chapter += 1;
        }
        let end = (section.start_page + section.page_count.max(1)).min(page_count);
        for (page, info) in infos.iter_mut().enumerate().take(end).skip(section.start_page) {
            info.region = Some(region);
            info.chapter_opener = section.doc_id.is_some() && page == section.start_page;
            info.chapter = section.label.clone();
            info.chapter_number = if region == Region::Body {
                chapter.to_string()
            } else {
                String::new()
            };
        }
    }
    let mut seen: Vec<Region> = Vec::new();
    for info in &mut infos {
        if let Some(region) = info.region {
            if !seen.contains(&region) {
                seen.push(region);
                info.first_of_region = true;
            }
        }
    }
    infos
}

/// The printed page number of every page, by position. The title page counts
/// but prints nothing; a region may restart at 1 and use its own numerals.
fn page_labels(settings: &ExportSettings, infos: &[PageInfo]) -> Vec<String> {
    let hf = &settings.header_footer;
    let mut number = hf.start_number;
    let mut previous: Option<Region> = None;
    let mut labels = Vec::with_capacity(infos.len());
    for info in infos {
        if let Some(region) = info.region {
            if previous.is_some() && previous != Some(region) {
                let restart = match region {
                    Region::Body => hf.restart_body_numbering,
                    Region::Front => hf.front.restart_numbering,
                    Region::Back => hf.back.restart_numbering,
                };
                if restart {
                    number = 1;
                }
            }
            previous = Some(region);
        }
        let format = match info.region {
            Some(Region::Front) => hf.front.number_format,
            Some(Region::Back) => hf.back.number_format,
            _ => hf.number_format,
        };
        labels.push(if info.region.is_some() { format.format(number) } else { String::new() });
        number += 1;
    }
    labels
}

fn expand_fields(
    text: &str,
    project: &Project,
    settings: &ExportSettings,
    info: &PageInfo,
    label: &str,
    total: usize,
) -> String {
    let page = if settings.header_footer.page_numbers { label } else { "" };
    text.replace("{page}", page)
        .replace("{pages}", &total.to_string())
        .replace("{title}", project.title.trim())
        .replace("{author}", project.author.trim())
        .replace("{chapter_number}", &info.chapter_number)
        .replace("{chapter}", &info.chapter)
        .trim()
        .to_owned()
}

fn apply_prose_furniture(
    project: &Project,
    settings: &ExportSettings,
    frame: &Frame,
    pages: &mut [PdfPageLayout],
    infos: &[PageInfo],
    labels: &[String],
    face: Face,
) {
    let hf = &settings.header_footer;
    let size = hf.size.clamp(5.0, 24.0);
    let total = pages.len();
    let left = frame.left;
    let right = frame.width - frame.right;
    for (index, page) in pages.iter_mut().enumerate() {
        let info = &infos[index];
        let Some(region) = info.region else { continue };
        let furniture = match region {
            Region::Body => &hf.body,
            Region::Front | Region::Back => {
                let r = if region == Region::Front { &hf.front } else { &hf.back };
                match r.mode {
                    portmanteau_core::RegionMode::None => continue,
                    portmanteau_core::RegionMode::Custom => &r.furniture,
                    portmanteau_core::RegionMode::SameAsBody => &hf.body,
                }
            }
        };
        // Page 1 is a right-hand page, so counting from the first page, odd
        // pages sit on the right.
        let left_hand = index % 2 == 1;
        let slots = if hf.different_first_page && info.first_of_region {
            &furniture.first
        } else if hf.different_odd_even && left_hand {
            &furniture.even
        } else {
            &furniture.odd
        };
        let header_off = hf.no_header_on_chapter_openers && info.chapter_opener;
        for (row, texts) in [(0, &slots.header), (1, &slots.footer)] {
            if row == 0 && header_off {
                continue;
            }
            let baseline = if row == 0 {
                hf.header_spacing.max(12.0)
            } else {
                frame.height - hf.footer_spacing.max(12.0)
            };
            for (column, raw) in texts.iter().enumerate() {
                let text = expand_fields(raw, project, settings, info, &labels[index], total);
                if text.is_empty() {
                    continue;
                }
                let width = text_width(&text, face, size);
                let align = [Alignment::Left, Alignment::Center, Alignment::Right][column];
                page.items.push(PdfText {
                    x: aligned_x(align, width, left, right),
                    baseline,
                    size,
                    segments: vec![PdfSegment { text, face }],
                    source: None,
                });
            }
        }
    }
}

fn aligned_x(align: Alignment, width: f32, left: f32, right: f32) -> f32 {
    let available = (right - left).max(1.0);
    let width = width.min(available);
    match align {
        Alignment::Center => left + (available - width) * 0.5,
        Alignment::Right => right - width,
        Alignment::Left | Alignment::Justify => left,
    }
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

fn krilla_font(face: Face) -> krilla::text::Font {
    use std::sync::OnceLock;
    static FONTS: OnceLock<[krilla::text::Font; 10]> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        std::array::from_fn(|index| {
            let data = match index {
                0 => SERIF_REGULAR,
                1 => SERIF_BOLD,
                2 => SERIF_ITALIC,
                3 => SANS_REGULAR,
                4 => SANS_BOLD,
                5 => SANS_ITALIC,
                6 => MONO_REGULAR,
                7 => MONO_BOLD,
                8 => MONO_ITALIC,
                _ => FALLBACK,
            };
            krilla::text::Font::new(data.into(), 0)
                .unwrap_or_else(|| panic!("bundled font {index} could not be loaded"))
        })
    });
    fonts[face.index()].clone()
}

fn draw(project: &Project, layout: &PdfLayout) -> Result<Vec<u8>, String> {
    use krilla::geom::Point;
    use krilla::page::PageSettings;
    use krilla::paint::Fill;
    use krilla::text::TextDirection;
    use krilla::Document;

    let mut document = Document::new();
    let mut metadata = krilla::metadata::Metadata::new()
        .title(project.title.clone())
        .creator("Portmanteau".into())
        .producer("Portmanteau".into());
    if !project.author.trim().is_empty() {
        metadata = metadata.authors(vec![project.author.clone()]);
    }
    document.set_metadata(metadata);

    for page_layout in &layout.pages {
        let Some(settings) = PageSettings::from_wh(layout.width, layout.height) else {
            continue;
        };
        let mut page = document.start_page_with(settings);
        let mut links: Vec<(krilla::geom::Rect, String)> = Vec::new();
        let mut surface = page.surface();
        surface.set_fill(Some(Fill::default()));
        for image in &page_layout.images {
            let data: krilla::Data = image.picture.bytes.clone().into();
            let decoded = if image.picture.ext == "png" {
                krilla::image::Image::from_png(data, true)
            } else {
                krilla::image::Image::from_jpeg(data, true)
            };
            let Ok(decoded) = decoded else { continue };
            let Some(size) = krilla::geom::Size::from_wh(image.width, image.height) else { continue };
            surface.push_transform(&krilla::geom::Transform::from_translate(image.x, image.y));
            surface.draw_image(decoded, size);
            surface.pop();
        }
        for boxed in &page_layout.boxes {
            let (x0, y0, x1, y1) = (boxed.x, boxed.y, boxed.x + boxed.width, boxed.y + boxed.height);
            let mut builder = krilla::geom::PathBuilder::new();
            for (on, from, to) in [
                (boxed.top, (x0, y0), (x1, y0)),
                (boxed.right, (x1, y0), (x1, y1)),
                (boxed.bottom, (x1, y1), (x0, y1)),
                (boxed.left, (x0, y1), (x0, y0)),
            ] {
                if on {
                    builder.move_to(from.0, from.1);
                    builder.line_to(to.0, to.1);
                }
            }
            if let Some(path) = builder.finish() {
                surface.set_fill(None);
                surface.set_stroke(Some(krilla::paint::Stroke { width: boxed.stroke, ..Default::default() }));
                surface.draw_path(&path);
                surface.set_stroke(None);
                surface.set_fill(Some(Fill::default()));
            }
        }
        for item in &page_layout.items {
            let mut x = item.x;
            for segment in &item.segments {
                if segment.text.is_empty() {
                    continue;
                }
                let size = item.size;
                let baseline = item.baseline;
                if segment.face.highlight {
                    let width = text_width(&segment.text, segment.face, size);
                    if let Some(rect) = krilla::geom::Rect::from_xywh(x, baseline - size * 0.82, width, size * 1.05) {
                        let mut builder = krilla::geom::PathBuilder::new();
                        builder.push_rect(rect);
                        if let Some(path) = builder.finish() {
                            surface.set_fill(Some(Fill { paint: krilla::color::rgb::Color::new(255, 235, 120).into(), ..Fill::default() }));
                            surface.draw_path(&path);
                            surface.set_fill(Some(Fill::default()));
                        }
                    }
                }
                surface.draw_text(
                    Point::from_xy(x, baseline),
                    krilla_font(segment.face),
                    size,
                    &segment.text,
                    false,
                    TextDirection::LeftToRight,
                );
                let width = text_width(&segment.text, segment.face, size);
                if let Some(url) = link_url(segment.face.link) {
                    if let Some(rect) = krilla::geom::Rect::from_xywh(x, baseline - size * 0.85, width, size * 1.1) {
                        links.push((rect, url));
                    }
                }
                for (on, offset) in [(segment.face.underline, 0.12), (segment.face.strike, -0.3)] {
                    if !on {
                        continue;
                    }
                    let thickness = (size / 18.0).max(0.4);
                    let y = baseline + offset * size;
                    if let Some(rect) = krilla::geom::Rect::from_xywh(x, y, width, thickness) {
                        let mut builder = krilla::geom::PathBuilder::new();
                        builder.push_rect(rect);
                        if let Some(path) = builder.finish() {
                            surface.draw_path(&path);
                        }
                    }
                }
                x += width;
            }
        }
        surface.finish();
        for jump in &page_layout.jumps {
            use krilla::annotation::{LinkAnnotation, Target};
            use krilla::destination::{Destination, XyzDestination};
            if jump.page >= layout.pages.len() {
                continue;
            }
            if let Some(rect) = krilla::geom::Rect::from_xywh(jump.x, jump.y, jump.width, jump.height) {
                let to = XyzDestination::new(jump.page, Point::from_xy(0.0, 0.0));
                page.add_annotation(LinkAnnotation::new(rect, Target::Destination(Destination::Xyz(to))).into());
            }
        }
        for (rect, url) in links {
            use krilla::annotation::{LinkAnnotation, Target};
            use krilla::action::{Action, LinkAction};
            let annotation = LinkAnnotation::new(rect, Target::Action(Action::Link(LinkAction::new(url))));
            page.add_annotation(annotation.into());
        }
        page.finish();
    }

    document
        .finish()
        .map_err(|error| format!("The PDF could not be written: {error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mm_to_pt;
    use portmanteau_core::{ExportKind, Project};

    fn demo() -> Project {
        portmanteau_core::sample::demo()
    }

    fn plain_prose_settings(project: &Project) -> ExportSettings {
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.paper = portmanteau_core::PaperSize::Letter;
        settings.include_title_page = false;
        settings.include_toc = false;
        settings.header_footer.page_numbers = false;
        settings
    }

    fn right_edge(item: &PdfText) -> f32 {
        let size = item.size;
        item.x
            + item
                .segments
                .iter()
                .map(|segment| text_width(&segment.text, segment.face, size))
                .sum::<f32>()
    }

    #[test]
    fn custom_margins_move_the_prose_text_block() {
        let project = demo();
        let mut settings = plain_prose_settings(&project);
        settings.margins = Some(portmanteau_core::PageMargins {
            left: 90.0,
            right: 36.0,
            top: 54.0,
            bottom: 108.0,
        });
        let layout = pdf_layout(&project, &settings);
        let items: Vec<&PdfText> = layout.pages.iter().flat_map(|page| &page.items).collect();
        let left = items.iter().map(|item| item.x).fold(f32::MAX, f32::min);
        let right = items.iter().map(|item| right_edge(item)).fold(0.0, f32::max);
        assert!((left - 90.0).abs() < 0.5, "left edge {left}");
        assert!(right <= 612.0 - 36.0 + 0.5, "right edge {right}");
        let bottom = items.iter().map(|item| item.baseline).fold(0.0, f32::max);
        assert!(bottom <= 792.0 - 108.0 + 0.5, "lowest baseline {bottom}");
    }

    #[test]
    fn justified_lines_fill_the_measure_and_the_last_line_stays_ragged() {
        let project = demo();
        let mut settings = plain_prose_settings(&project);
        settings.styles.body.align = Alignment::Justify;
        settings.styles.body.indent = 0.0;
        settings.styles.body.right_indent = 0.0;
        let layout = pdf_layout(&project, &settings);
        let edge = 612.0 - mm_to_pt(20.0);
        // Group words back into lines by baseline, then look at each line's end.
        let mut ends: Vec<(f32, f32)> = Vec::new();
        for page in &layout.pages {
            for item in &page.items {
                match ends.iter_mut().find(|(baseline, _)| (*baseline - item.baseline).abs() < 0.01) {
                    Some((_, end)) => *end = end.max(right_edge(item)),
                    None => ends.push((item.baseline, right_edge(item))),
                }
            }
        }
        let full = ends.iter().filter(|(_, end)| (end - edge).abs() < 0.5).count();
        let beyond = ends.iter().filter(|(_, end)| *end > edge + 0.5).count();
        assert!(full >= 5, "expected justified lines to reach the right edge, got {full}");
        assert_eq!(beyond, 0, "no line may pass the right margin");
        assert!(full < ends.len(), "last lines of paragraphs must stay ragged");
    }

    #[test]
    fn title_page_honours_each_title_alignment() {
        let project = demo();
        let mut settings = plain_prose_settings(&project);
        settings.include_title_page = true;
        let find = |settings: &ExportSettings| {
            let layout = pdf_layout(&project, settings);
            let title = layout.pages[0]
                .items
                .iter()
                .find(|item| item.segments.iter().any(|s| s.text.contains("The Salt Road")))
                .expect("title on the first page")
                .clone();
            (title.x, right_edge(&title))
        };
        settings.styles.title_page_title.align = Alignment::Left;
        let (x_left, _) = find(&settings);
        settings.styles.title_page_title.align = Alignment::Right;
        let (_, end_right) = find(&settings);
        settings.styles.title_page_title.align = Alignment::Center;
        let (x_mid, end_mid) = find(&settings);
        let margin = mm_to_pt(20.0);
        assert!((x_left - margin).abs() < 0.5);
        assert!((end_right - (612.0 - margin)).abs() < 0.5);
        assert!(((x_mid + end_mid) / 2.0 - 306.0).abs() < 0.5);
    }

    fn script_settings(project: &Project, kind: &str) -> ExportSettings {
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.paper = portmanteau_core::PaperSize::Letter;
        settings.compile_type = match kind {
            "tv" => Some(portmanteau_core::CompileType::TvScript),
            "stage" => Some(portmanteau_core::CompileType::StagePlay),
            _ => Some(portmanteau_core::CompileType::Screenplay),
        };
        settings
    }

    #[test]
    fn script_layout_uses_letter_and_the_sheet_margins() {
        let project = demo();
        let mut settings = script_settings(&project, "tv");
        settings.include_title_page = false;
        let layout = pdf_layout(&project, &settings);
        assert!((layout.width - 612.0).abs() < 0.5, "width {}", layout.width);
        assert!((layout.height - 792.0).abs() < 0.5, "height {}", layout.height);
        let first_text = layout
            .pages
            .iter()
            .find_map(|page| page.items.first())
            .expect("a script line");
        let left = first_text.x;
        assert!(
            (left - 108.0).abs() < 1.0,
            "scene action should start at the 1.5in margin, got {left}"
        );
    }

    fn item_text(item: &PdfText) -> String {
        item.segments.iter().map(|segment| segment.text.as_str()).collect()
    }

    /// Find one laid-out line by the text it starts with.
    fn line_starting_with<'a>(layout: &'a PdfLayout, prefix: &str) -> &'a PdfText {
        layout
            .pages
            .iter()
            .flat_map(|page| &page.items)
            .find(|item| item_text(item).starts_with(prefix))
            .unwrap_or_else(|| panic!("no laid-out line starts with {prefix:?}"))
    }

    #[test]
    fn letter_script_columns_use_the_standard_screenplay_geometry() {
        let project = demo();
        let mut settings = script_settings(&project, "tv");
        settings.include_title_page = false;
        let layout = pdf_layout(&project, &settings);

        // 1.5" margin, character cue 2.2" further in, dialogue 1" in with a
        // 1.5" right inset. Dialogue therefore spans 2.5"–6".
        let cue = layout
            .pages
            .iter()
            .flat_map(|page| &page.items)
            .find(|item| item_text(item) == "MARA")
            .expect("a character cue");
        assert!((cue.x - 266.4).abs() < 1.0, "cue at {}", cue.x);
        let dialogue = line_starting_with(&layout, "The chart");
        assert!(
            (dialogue.x - 180.0).abs() < 1.0,
            "dialogue at {}",
            dialogue.x
        );
        // The 3.5" dialogue column fits all but the last word on one line.
        let full_line = line_starting_with(&layout, "The chart says there's a channel");
        assert!(item_text(full_line).starts_with("The chart says there's a channel"));
        let last_line = line_starting_with(&layout, "here.");
        assert!((last_line.x - 180.0).abs() < 1.0, "here. at {}", last_line.x);
    }

    #[test]
    fn narrow_paper_scales_the_whole_script_sheet() {
        let project = demo();
        let mut settings = script_settings(&project, "tv");
        settings.paper = portmanteau_core::PaperSize::A5;
        settings.include_title_page = false;
        let layout = pdf_layout(&project, &settings);
        let scale = layout.width / 612.0;

        // Margins, type and indents reduce together: the A5 page is the Letter
        // sheet at 68.5%, not 12 pt type squeezed inside 1.5" margins. Dialogue
        // therefore starts at 1.71" and holds the same words per line.
        let dialogue = line_starting_with(&layout, "The chart");
        assert!(
            (dialogue.x - (108.0 + 72.0) * scale).abs() < 1.0,
            "dialogue at {}, expected {}",
            dialogue.x,
            (108.0 + 72.0) * scale
        );
        assert!(
            (dialogue.size - 12.0 * scale).abs() < 0.05,
            "dialogue type is {} pt, expected {}",
            dialogue.size,
            12.0 * scale
        );
        assert!(
            item_text(line_starting_with(&layout, "(to herself)")).contains("(to herself)"),
            "the parenthetical should fit on one line"
        );
        assert!(
            item_text(dialogue).chars().count() > 10,
            "the first dialogue line should hold several words, got {:?}",
            item_text(dialogue)
        );
        // The editor fits "…The harbour" on one line. An overflowing trailing
        // space used to move the last word down a line, so the line breaks no
        // longer matched the page on screen.
        assert!(
            item_text(line_starting_with(&layout, "The sea has gone out"))
                .ends_with("harbour"),
            "the action line should break exactly as it does in the editor"
        );
        // Same characters per line as the editor, so the scene heading still
        // fits on one line.
        assert!(
            layout
                .pages
                .iter()
                .flat_map(|page| &page.items)
                .any(|item| item_text(item).contains("BREAKWATER — DAWN")),
            "the scene heading should survive on one line"
        );
    }



    #[test]
    fn script_sections_account_for_every_page() {
        let project = demo();
        for kind in ["tv", "stage"] {
            let settings = script_settings(&project, kind);
            let layout = pdf_layout(&project, &settings);
            // Documents run on from one another, so sections may share a page;
            // what must hold is that every page belongs to some section and
            // none points past the end.
            let mut covered = vec![false; layout.page_count()];
            for section in &layout.sections {
                assert!(section.page_count > 0, "{kind}: {section:?}");
                let end = section.start_page + section.page_count;
                assert!(end <= layout.page_count(), "{kind}: {section:?}");
                for seen in &mut covered[section.start_page..end] {
                    *seen = true;
                }
            }
            assert!(covered.iter().all(|c| *c), "{kind}: {:?}", layout.sections);
        }
    }

    #[test]
    fn a_scene_that_runs_on_starts_on_the_page_still_being_filled() {
        let mut p = Project::new("Run on", portmanteau_core::ProjectKind::Television);
        for (title, kind) in [
            ("Episode 1", DocKind::Chapter),
            ("Scene a", DocKind::Scene),
            ("Scene b", DocKind::Scene),
        ] {
            let id = p.add_document(None, title, kind, portmanteau_core::Medium::TvScript);
            let doc = p.documents.iter_mut().find(|d| d.id == id).unwrap();
            doc.content =
                portmanteau_core::RichDocument::from_plain_text(&format!("INT. {title} - DAY\n\nSomeone speaks."), "action");
        }
        let mut settings = p.settings_for(ExportKind::Pdf);
        settings.compile_type = Some(portmanteau_core::CompileType::TvScript);
        settings.include_title_page = false;
        let layout = pdf_layout(&p, &settings);
        assert_eq!(layout.page_count(), 1, "three short documents share a page");
        for section in &layout.sections {
            assert_eq!((section.start_page, section.page_count), (0, 1), "{section:?}");
            assert!(section.doc_id.is_some());
        }
    }

    #[test]
    fn prose_sections_account_for_every_page() {
        let project = demo();
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.compile_type = Some(portmanteau_core::CompileType::Prose);
        let layout = pdf_layout(&project, &settings);
        let sum: usize = layout.sections.iter().map(|section| section.page_count).sum();
        assert_eq!(sum, layout.page_count(), "{:?}", layout.sections);
    }

    #[test]
    fn paper_choice_moves_script_pages_to_a4() {
        let project = demo();
        let mut settings = script_settings(&project, "tv");
        settings.paper = portmanteau_core::PaperSize::A4;
        let layout = pdf_layout(&project, &settings);
        assert!((layout.width - 595.28).abs() < 0.5, "A4 width {}", layout.width);
        assert!((layout.height - 841.89).abs() < 0.5, "A4 height {}", layout.height);
    }

    /// One scene with a single action line and no transitions of any kind.
    fn silent_script() -> Project {
        let mut project = Project::new("Silent", portmanteau_core::ProjectKind::Film);
        let draft = project.folder_id("Contents").unwrap();
        let id = project.add_document(
            Some(draft),
            "Scene",
            DocKind::Scene,
            portmanteau_core::Medium::Screenplay,
        );
        let doc = project.document_mut(&id).unwrap();
        doc.content = portmanteau_core::RichDocument {
            paragraphs: vec![portmanteau_core::RichParagraph { parallel: false,
                style_id: "action".into(),
                content: vec![InlineContent::Text(portmanteau_core::TextRun::plain(
                    "A room with no exits.",
                ))],
            }],
        };
        project
    }

    #[test]
    fn compiler_does_not_add_transitions() {
        let project = silent_script();
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_scene_numbers = false;
        settings.include_title_page = false;
        let layout = pdf_layout(&project, &settings);
        let text: String = layout
            .pages
            .iter()
            .flat_map(|page| page.items.iter())
            .flat_map(|item| item.segments.iter())
            .map(|segment| segment.text.as_str())
            .collect();
        assert!(text.contains("A room with no exits."), "{text}");
        assert!(!text.contains("FADE IN"), "{text}");
    }

    // ---- Real PDFs, checked with the poppler tools when present -------------

    fn tool_available(name: &str) -> bool {
        // The Windows CI image's poppler prints text with a different encoding,
        // so these checks run on Linux and macOS only.
        if cfg!(windows) {
            return false;
        }
        std::process::Command::new("sh")
            .arg("-c")
            .arg(format!("command -v {name}"))
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    }

    fn temp_pdf(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("portmanteau-pdf-tests");
        std::fs::create_dir_all(&dir).expect("temp directory");
        let path = dir.join(format!("{}-{name}.pdf", std::process::id()));
        std::fs::write(&path, bytes).expect("write pdf");
        path
    }

    fn run_tool(tool: &str, args: &[&str], path: &std::path::Path) -> String {
        let out = std::process::Command::new(tool)
            .args(args)
            .arg(path)
            .output()
            .unwrap_or_else(|_| panic!("{tool} should run"));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// pdftotext writes next to the PDF unless told to use standard output.
    fn text_from_pdf(args: &[&str], path: &std::path::Path) -> String {
        let out = std::process::Command::new("pdftotext")
            .args(args)
            .arg(path)
            .arg("-")
            .output()
            .expect("pdftotext should run");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn page_size_pts(report: &str) -> (f32, f32) {
        let line = report
            .lines()
            .find(|line| line.starts_with("Page size:"))
            .unwrap_or_else(|| panic!("no page size in\n{report}"));
        let numbers: Vec<f32> = line
            .split_whitespace()
            .filter_map(|word| word.parse::<f32>().ok())
            .collect();
        (numbers[0], numbers[1])
    }

    #[test]
    fn pdfinfo_confirms_the_paper_size_and_page_count() {
        if !tool_available("pdfinfo") {
            return;
        }
        let project = demo();
        let mut settings = script_settings(&project, "tv");
        for (paper, expected) in [
            (portmanteau_core::PaperSize::Letter, (612.0, 792.0)),
            (portmanteau_core::PaperSize::A4, (595.28, 841.89)),
        ] {
            settings.paper = paper;
            let layout = pdf_layout(&project, &settings);
            let path = temp_pdf(paper.label(), &draw(&project, &layout).unwrap());
            let info = run_tool("pdfinfo", &[], &path);
            let (width, height) = page_size_pts(&info);
            assert!(
                (width - expected.0).abs() < 0.5 && (height - expected.1).abs() < 0.5,
                "{} should be {:?} pts, got {width} x {height}",
                paper.label(),
                expected
            );
            let pages = info
                .lines()
                .find(|line| line.starts_with("Pages:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|count| count.parse::<usize>().ok())
                .expect("page count");
            assert_eq!(pages, layout.page_count(), "{}", paper.label());
        }
    }

    #[test]
    fn pdffonts_reports_subsetted_embedded_fonts() {
        if !tool_available("pdffonts") {
            return;
        }
        let project = demo();
        let settings = script_settings(&project, "tv");
        let path = temp_pdf("fonts", &pdf_manuscript(&project, &settings));
        let report = run_tool("pdffonts", &[], &path);
        let mut fonts = 0;
        for line in report.lines().skip(2).filter(|line| !line.trim().is_empty()) {
            fonts += 1;
            assert!(line.contains('+'), "font should be subsetted: {line}");
            assert!(
                line.contains(" yes yes yes "),
                "font should be embedded with a Unicode map: {line}"
            );
        }
        assert!(fonts > 0, "no fonts reported:\n{report}");
    }

    #[test]
    fn pdftotext_round_trips_the_writers_own_text() {
        if !tool_available("pdftotext") {
            return;
        }
        let project = silent_script();
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = false;
        settings.header_footer.page_numbers = false;
        let path = temp_pdf("script-text", &pdf_manuscript(&project, &settings));
        let text = text_from_pdf(&[], &path);
        assert!(text.contains("A room with no exits."), "{text}");
        assert!(
            !text.contains("FADE IN"),
            "the compiler must not invent a transition:\n{text}"
        );

        let mut project = Project::new("Dashes", portmanteau_core::ProjectKind::Novel);
        let draft = project.folder_id("Contents").unwrap();
        let id = project.add_document(
            Some(draft),
            "Chapter",
            DocKind::Chapter,
            portmanteau_core::Medium::Prose,
        );
        project
            .document_mut(&id)
            .unwrap()
            .set_plain_text("She waited — then left.");
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = false;
        settings.include_toc = false;
        let path = temp_pdf("prose-text", &pdf_manuscript(&project, &settings));
        let text = text_from_pdf(&[], &path);
        assert!(text.contains('—'), "the en dash should survive:\n{text}");
    }

    #[test]
    fn script_page_numbers_start_at_one_at_the_top_right() {
        if !tool_available("pdftotext") {
            return;
        }
        let project = demo();
        let mut settings = script_settings(&project, "tv");
        settings.include_title_page = true;
        settings.header_footer.page_numbers = true;
        let layout = pdf_layout(&project, &settings);
        assert!(layout.page_count() >= 2, "the demo needs a script page");
        let path = temp_pdf("numbering", &draw(&project, &layout).unwrap());
        let xml = text_from_pdf(&["-bbox"], &path);
        let pages: Vec<&str> = xml.split("<page ").skip(1).collect();
        assert!(pages.len() >= 2, "expected a title page and a script page");
        let word = pages[1]
            .split("<word ")
            .skip(1)
            .find(|word| word.contains(">1.</word>"))
            .unwrap_or_else(|| panic!("first script page should be numbered 1:\n{}", pages[1]));
        let attr = |name: &str| -> f32 {
            let rest = word
                .split_once(&format!("{name}=\""))
                .unwrap_or_else(|| panic!("no {name} in {word}"))
                .1;
            rest.split('"').next().unwrap().parse().unwrap()
        };
        let x_max = attr("xMax");
        let y_min = attr("yMin");
        assert!(
            (x_max - 540.0).abs() < 2.0,
            "page number should hug the right margin, xMax {x_max}"
        );
        assert!(
            y_min < 60.0,
            "page number should sit above the text block, yMin {y_min}"
        );

        // The drawing pass must place text where the layout put it: the
        // leftmost word on the script page starts at the stylesheet margin.
        let min_x = pages[1]
            .split("<word ")
            .skip(1)
            .filter_map(|word| {
                let (_, rest) = word.split_once("xMin=\"")?;
                rest.split('"').next()?.parse::<f32>().ok()
            })
            .fold(f32::INFINITY, f32::min);
        let plan = project.compile_plan(&settings);
        let left = project
            .style_sheet_for(plan.included.first().copied().expect("included script"))
            .margins
            .left;
        assert!(
            (min_x - left).abs() < 0.6,
            "script text should start at {left} pt, got {min_x}"
        );
    }

    #[test]
    fn prose_title_page_follows_the_title_style_size() {
        let mut project = Project::new("Needle", portmanteau_core::ProjectKind::Novel);
        let draft = project.folder_id("Contents").unwrap();
        project.add_document(Some(draft), "One", DocKind::Chapter, portmanteau_core::Medium::Prose);
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = true;
        settings.include_toc = false;
        settings.styles.title_page_title.size = 30.0;
        let layout = pdf_layout(&project, &settings);
        let title = layout.pages[0]
            .items
            .iter()
            .find(|item| item.segments.iter().any(|segment| segment.text.contains("Needle")))
            .expect("the title page carries the project title");
        assert_eq!(title.size, 30.0);
    }

    #[test]
    fn prose_centered_chapter_heading_shifts_toward_the_middle() {
        let mut project = Project::new("Heading", portmanteau_core::ProjectKind::Novel);
        let draft = project.folder_id("Contents").unwrap();
        project.add_document(
            Some(draft),
            "Needle Chapter",
            DocKind::Chapter,
            portmanteau_core::Medium::Prose,
        );
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = false;
        settings.include_toc = false;
        settings.header_footer.page_numbers = false;
        settings.include_chapter_numbers = false;

        let heading_x = |settings: &ExportSettings| {
            let layout = pdf_layout(&project, settings);
            layout
                .pages
                .iter()
                .flat_map(|page| page.items.iter())
                .find(|item| {
                    item.segments
                        .iter()
                        .any(|segment| segment.text.to_lowercase().contains("needle"))
                })
                .map(|item| item.x)
                .expect("the chapter heading")
        };
        settings.styles.chapter_heading.align = Alignment::Left;
        let left = heading_x(&settings);
        settings.styles.chapter_heading.align = Alignment::Center;
        let centered = heading_x(&settings);
        assert!(
            centered > left + 40.0,
            "centred heading should move right: left {left}, centred {centered}"
        );
    }

    fn page_has(layout: &PdfLayout, page: usize, text: &str) -> bool {
        layout.pages[page]
            .items
            .iter()
            .any(|item| item.segments.iter().any(|segment| segment.text == text))
    }

    /// Three chapters of several pages each, set on a small trim.
    fn long_book() -> (Project, ExportSettings) {
        let mut project = Project::new("Long Book", portmanteau_core::ProjectKind::Novel);
        project.author = "A. Writer".into();
        let draft = project.folder_id("Contents").unwrap();
        for n in 1..=3 {
            let id = project.add_document(
                Some(draft.clone()),
                format!("Chapter {n}"),
                DocKind::Chapter,
                portmanteau_core::Medium::Prose,
            );
            let text = vec!["A paragraph of ordinary words to fill the page. ".repeat(12); 30].join("\n");
            project.document_mut(&id).unwrap().set_plain_text(&text);
        }
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.paper = portmanteau_core::PaperSize::Trade5x8;
        settings.include_toc = false;
        (project, settings)
    }

    /// A page inside a chapter, not the one where it opens.
    fn mid_chapter_page(layout: &PdfLayout, odd: bool) -> usize {
        (1..layout.pages.len())
            .find(|page| {
                page % 2 == usize::from(!odd)
                    && !layout.sections.iter().any(|s| s.start_page == *page)
            })
            .expect("the demo has multi-page chapters at this trim")
    }

    #[test]
    fn headers_use_fields_and_leave_chapter_openers_bare() {
        let (project, mut settings) = long_book();
        settings.header_footer.body.odd.header[1] = "{title}".into();
        let title = project.title.trim().to_owned();

        let layout = pdf_layout(&project, &settings);
        let opener = layout.sections.iter().find(|s| s.doc_id.is_some()).unwrap().start_page;
        assert!(!page_has(&layout, opener, &title), "no head where a chapter opens");
        let mid = mid_chapter_page(&layout, true);
        assert!(page_has(&layout, mid, &title));

        settings.header_footer.no_header_on_chapter_openers = false;
        let layout = pdf_layout(&project, &settings);
        assert!(page_has(&layout, opener, &title));
    }

    #[test]
    fn odd_and_even_pages_can_carry_different_text() {
        let (project, mut settings) = long_book();
        let hf = &mut settings.header_footer;
        hf.no_header_on_chapter_openers = false;
        hf.different_odd_even = true;
        hf.body.even.header[0] = "{author}".into();
        hf.body.odd.header[2] = "Right-hand head".into();
        let author = project.author.trim().to_owned();
        assert!(!author.is_empty());

        let layout = pdf_layout(&project, &settings);
        let verso = mid_chapter_page(&layout, false);
        let recto = mid_chapter_page(&layout, true);
        assert!(page_has(&layout, verso, &author));
        assert!(!page_has(&layout, verso, "Right-hand head"));
        assert!(page_has(&layout, recto, "Right-hand head"));
        assert!(!page_has(&layout, recto, &author));
    }

    #[test]
    fn the_running_chapter_field_follows_the_page() {
        let (project, mut settings) = long_book();
        settings.header_footer.no_header_on_chapter_openers = false;
        settings.header_footer.body.odd.header[1] = "{chapter_number}: {chapter}".into();
        let layout = pdf_layout(&project, &settings);
        let section = layout.sections.iter().find(|s| s.doc_id.is_some()).unwrap();
        let expected = format!("1: {}", section.label);
        assert!(page_has(&layout, section.start_page, &expected), "{expected}");
    }

    #[test]
    fn regions_number_in_their_own_numerals_and_the_body_can_restart() {
        let mut project = Project::new("Regions", portmanteau_core::ProjectKind::Novel);
        let draft = project.folder_id("Contents").unwrap();
        project.add_document(Some(draft), "One", DocKind::Chapter, portmanteau_core::Medium::Prose);
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = true;
        settings.include_toc = true;
        settings.header_footer.front.number_format = portmanteau_core::NumberFormat::RomanLower;
        settings.header_footer.restart_body_numbering = true;
        let layout = pdf_layout(&project, &settings);
        // Title page, contents, then the chapter.
        assert_eq!(layout.pages.len(), 3);
        assert!(page_has(&layout, 1, "ii"), "contents is page ii");
        assert!(page_has(&layout, 2, "1"), "the body starts again at 1");
        assert!(!page_has(&layout, 0, "i"), "the title page prints no number");
        settings.header_footer.restart_body_numbering = false;
        let layout = pdf_layout(&project, &settings);
        assert!(page_has(&layout, 2, "3"));
    }

    #[test]
    fn different_first_page_swaps_the_templates_of_each_region() {
        let mut project = Project::new("First", portmanteau_core::ProjectKind::Novel);
        let draft = project.folder_id("Contents").unwrap();
        project.add_document(Some(draft), "One", DocKind::Chapter, portmanteau_core::Medium::Prose);
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = true;
        settings.include_toc = false;
        settings.header_footer.different_first_page = true;
        settings.header_footer.body.first.footer[1] = "Opening".into();
        let layout = pdf_layout(&project, &settings);
        assert!(page_has(&layout, 1, "Opening"));
        assert!(!page_has(&layout, 1, "2"), "the first page drops the usual number");
    }

    #[test]
    fn en_dash_is_not_lost() {
        let mut project = Project::new("Dashes", portmanteau_core::ProjectKind::Novel);
        let draft = project.folder_id("Contents").unwrap();
        let id = project.add_document(
            Some(draft),
            "Chapter",
            DocKind::Chapter,
            portmanteau_core::Medium::Prose,
        );
        project
            .document_mut(&id)
            .unwrap()
            .set_plain_text("She waited — then left.");
        let mut settings = project.settings_for(ExportKind::Pdf);
        settings.include_title_page = false;
        settings.include_toc = false;
        let layout = pdf_layout(&project, &settings);
        let text: String = layout
            .pages
            .iter()
            .flat_map(|page| page.items.iter())
            .flat_map(|item| item.segments.iter())
            .map(|segment| segment.text.as_str())
            .collect();
        assert!(text.contains('—'), "{text}");
    }
}
