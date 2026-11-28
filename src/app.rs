//! Portmanteau desktop shell.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;
use web_time::Instant;

use eframe::egui::{
    self, Align, CornerRadius, Frame, Id, Key, Layout, Margin, RichText,
    ScrollArea, Stroke, TextEdit, Vec2,
};

use portmanteau_api::Workspace;
use portmanteau_core::{
    AppSettings, DatabaseItem, DocKind, ElementKind, ExportKind, ItemKind, ProjectKind,
};

use crate::icons::{self, Icon};
use crate::theme::*;
use crate::i18n::tr;
use crate::ui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Write,
    Corkboard,
    Outline,
    Research,
    Search,
    Database,
    History,
    Project,
    Compile,
    Agent,
    Settings,
}

impl View {
    pub fn label(self) -> &'static str {
        match self {
            View::Write => tr("Write"),
            View::Corkboard => tr("Corkboard"),
            View::Outline => tr("Outline"),
            View::Research => tr("Research"),
            View::Search => tr("Search"),
            View::Database => tr("Database"),
            View::History => tr("Versions"),
            View::Project => tr("Project"),
            View::Compile => tr("Compile"),
            View::Agent => tr("Command desk"),
            View::Settings => tr("Settings"),
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            View::Write => Icon::Write,
            View::Corkboard => Icon::Corkboard,
            View::Outline => Icon::Outline,
            View::Research => Icon::Research,
            View::Search => Icon::Search,
            View::Database => Icon::Database,
            View::History => Icon::History,
            View::Project => Icon::Project,
            View::Compile => Icon::Compile,
            View::Agent => Icon::Agent,
            View::Settings => Icon::Settings,
        }
    }
    pub fn all() -> [View; 10] {
        [
            View::Write,
            View::Corkboard,
            View::Outline,
            View::Research,
            View::Search,
            View::Database,
            View::History,
            View::Project,
            View::Compile,
            View::Settings,
        ]
    }
    /// Development aid: `PORTMANTEAU_VIEW=corkboard` opens a workspace
    /// directly, which makes automated screenshots of each screen possible.
    pub fn from_key(key: &str) -> Option<View> {
        // The Command desk is intentionally absent from `all()` (it is opened
        // from the View menu), so resolve its keys explicitly.
        if key.eq_ignore_ascii_case("agent") || key.eq_ignore_ascii_case("command desk") {
            return Some(View::Agent);
        }
        View::all()
            .into_iter()
            .find(|v| format!("{v:?}").eq_ignore_ascii_case(key) || v.label().eq_ignore_ascii_case(key))
    }
}

fn rail_view_button(ui: &mut egui::Ui, view: View, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 44.0), egui::Sense::click());
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, CornerRadius::same(8), ACCENT_SOFT());
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() - 8.0, rect.top() + 11.0),
            Vec2::new(2.5, 22.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), ACCENT());
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(8), RAISED());
    }
    icons::draw(
        painter,
        rect.shrink(12.0),
        view.icon(),
        if active { ACCENT() } else { MUTED() },
    );
    resp.on_hover_text(view.label()).clicked()
}

fn initial_view() -> View {
    std::env::var("PORTMANTEAU_VIEW")
        .ok()
        .and_then(|key| View::from_key(key.trim()))
        .unwrap_or(View::Write)
}

/// Which group of settings the Compile screen is showing for the format.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CompileSection {
    /// What goes in: documents, front and back matter, switches.
    #[default]
    Contents,
    /// Paper, margins, headers and footers, cover.
    Layout,
    /// Element and paragraph styles.
    Styles,
}

/// How the Write editor presents the page. Continuous is the editable paper;
/// Paged is a read-only print preview built from the active export target.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteMode {
    Continuous,
    Paged,
}

impl WriteMode {
    pub fn label(self) -> &'static str {
        match self {
            WriteMode::Continuous => tr("Continuous"),
            WriteMode::Paged => tr("Paged"),
        }
    }
}

/// A path shortened for display: the home folder becomes `~`.
pub(crate) fn short_path(path: &Path) -> String {
    if let Some(home) = crate::settings::home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

/// The system file dialog for one of the path dialogs, starting near what is
/// already typed. `None` when the writer cancels.
fn browse_for(mode: PathDialog, current: &str) -> Option<String> {
    let start = Path::new(current.trim());
    let start_dir = if start.is_dir() { Some(start) } else { start.parent().filter(|p| p.is_dir()) };
    let mut dialog = crate::platform::FileDialog::new();
    if let Some(dir) = start_dir {
        dialog = dialog.set_directory(dir);
    }
    let picked = match mode {
        PathDialog::Open => dialog.set_title(tr("Open project")).pick_folder(),
        PathDialog::SaveAs => dialog
            .set_title(tr("Save project as"))
            .set_file_name("My Project.portmanteau")
            .save_file(),
    };
    picked.map(|path| path.display().to_string())
}

/// The image's stored description: `width` points wide (but no taller than
/// 1.4 times that) as a figure on its own paragraph, 20 points on the long side
/// as a glyph within a line of text.
fn image_object(
    file_name: &str,
    pixel_width: u32,
    pixel_height: u32,
    standalone: bool,
    alt: &str,
    caption: &str,
    width: f32,
) -> portmanteau_core::ImageObject {
    let scale = if standalone {
        (width / pixel_width.max(1) as f32).min(width * 1.4 / pixel_height.max(1) as f32)
    } else {
        20.0 / pixel_width.max(pixel_height).max(1) as f32
    };
    portmanteau_core::ImageObject {
        asset_id: format!("images/{file_name}"),
        alt_text: alt.trim().to_owned(),
        caption: caption.trim().to_owned(),
        width: Some(pixel_width as f32 * scale),
        height: Some(pixel_height as f32 * scale),
        ..Default::default()
    }
}

/// A link the desktop may be asked to open: web addresses with a host, and
/// nothing else. A project from elsewhere could carry any link it likes
/// (`file:`, a custom scheme, a command-looking string), so nothing but a plain
/// `http` or `https` address ever reaches the system's opener. (Email links are
/// deliberately not followed: `mailto:` can carry attachment and header
/// parameters that mail programs act on.) Whitespace, control characters,
/// backslashes, quotes, angle brackets and the characters shells and URL
/// handlers treat specially are refused too.
pub(crate) fn safe_external_url(link: &str) -> Option<&str> {
    let link = link.trim();
    if link.chars().any(|c| c.is_whitespace() || c.is_control() || "\\\"<>|^`".contains(c)) {
        return None;
    }
    let lower = link.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host
        .rsplit_once(':')
        .map_or(host, |(h, port)| if port.chars().all(|c| c.is_ascii_digit()) { h } else { host });
    (!host.is_empty() && host != "." && !host.starts_with('-')).then_some(link)
}

/// Ask the desktop to open a web address (already vetted by
/// `safe_external_url`). The address is one argument to the opener, never part
/// of a shell command line, so `&` or `;` in it mean nothing.
fn open_url(url: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target(url, "_blank");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[cfg(target_os = "macos")]
        let mut command = std::process::Command::new("open");
        // Not `explorer`: it treats its argument as a path or command, while the
        // protocol handler takes a URL and nothing else.
        #[cfg(target_os = "windows")]
        let mut command = {
            let mut command = std::process::Command::new("rundll32");
            command.arg("url.dll,FileProtocolHandler");
            command
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut command = std::process::Command::new("xdg-open");
        let _ = command.arg(url).spawn();
    }
}

/// Open a release page. Only GitHub addresses are ever opened from the update panel.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_release_page(url: &str) {
    if url.starts_with("https://github.com/") {
        open_url(url);
    }
}

/// Ask the desktop to open a folder itself (not the one above it).
pub(crate) fn open_folder(folder: &Path) {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    let _ = command.arg(folder).spawn();
}

/// Ask the desktop to open a file. When the file has been moved or deleted,
/// open its folder instead so the click still leads somewhere useful.
pub(crate) fn open_path(path: &Path) {
    let target = if path.is_file() {
        path.to_path_buf()
    } else {
        path.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| path.to_path_buf())
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    let _ = command.arg(&target).spawn();
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Document,
    Notes,
    History,
}

/// A place in a document's text to put the caret.
pub struct CaretRequest {
    pub doc_id: String,
    pub paragraph: usize,
    /// Characters into the paragraph.
    pub offset: usize,
    /// Characters to select from there (a found word); 0 places a bare caret.
    pub select: usize,
    /// Move the keyboard focus into the text (false while typing in the find bar).
    pub focus: bool,
}

pub struct Toast {
    pub message: String,
    pub detail: String,
    pub at: Instant,
    pub kind: ToastKind,
    /// A file the notice names; clicking the notice opens it.
    pub link: Option<std::path::PathBuf>,
}

/// A prepared revision comparison, owned by the shell so the modal can be
/// drawn after the view that opened it has finished painting.
#[derive(Clone)]
pub struct DiffState {
    pub doc_id: String,
    pub doc_title: String,
    pub snapshot_id: String,
    pub snapshot_name: String,
    pub created: String,
    pub added: usize,
    pub removed: usize,
    pub words_before: u32,
    pub words_after: u32,
    pub lines: Vec<portmanteau_core::DiffLine>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PathDialog {
    Open,
    SaveAs,
}

/// A character being created from the screenplay editor's "New character…"
/// entry. The document and block are remembered so the new name can be dropped
/// into the script when the modal closes.
#[derive(Clone)]
pub struct NewCharacterState {
    pub doc_id: String,
    pub block: usize,
    pub name: String,
    pub role: String,
}

#[derive(Clone, Debug)]
pub enum RichTextTarget {
    DocumentBody(String),
}

/// The picture the writer right-clicked: where its small settings window opens.
#[derive(Clone, Debug)]
pub struct PictureMenu {
    pub doc_id: String,
    pub paragraph: usize,
    pub pos: egui::Pos2,
    /// Tells one right-click from the next, so each opens fresh at the
    /// pointer but can then be dragged by its title bar.
    pub serial: u64,
}

#[derive(Clone, Debug)]
pub struct ImageInsertState {
    pub target: RichTextTarget,
    pub range: Range<usize>,
    pub path: String,
    pub alt_text: String,
    pub caption: String,
    pub standalone: bool,
    /// How wide a picture on its own paragraph prints, in points.
    pub width: f32,
    pub error: String,
}

/// A picture on its own paragraph starts 4.5 inches wide (it shrinks to fit a
/// narrower page); the Insert image window offers other sizes.
pub const DEFAULT_PICTURE_WIDTH: f32 = 324.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Ok,
    Error,
    Info,
}

pub struct PortmanteauApp {
    pub ws: Workspace,
    pub settings: AppSettings,
    pub view: View,
    /// The output format the Compile screen is showing.
    pub compile_format: ExportKind,
    /// Selected group of settings (Contents, Layout, Styles) under it.
    pub compile_section: CompileSection,
    /// Selected tab on the Settings screen: 0 = Preferences, 1 = Display, 2 = Appearance.
    pub settings_tab: usize,
    /// Every theme on offer: the built-ins, then the themes folder's files.
    pub themes: Vec<crate::theme::Theme>,
    /// One line per theme file that could not be read.
    pub theme_problems: Vec<String>,
    /// Every interface language on offer: English, the built-ins, then the languages folder.
    pub languages: Vec<crate::i18n::Language>,
    pub language_problems: Vec<String>,
    /// The Global sliders of the theme being edited (temporary, never saved).
    pub theme_adjust: Option<crate::ui::views::appearance::ThemeAdjust>,
    pub write_mode: WriteMode,
    /// The page currently at the top of the Paged preview, for the toolbar
    /// readout. Updated after the pages are drawn.
    pub paged_page: usize,
    /// Current page of the Compile screen's single-page preview. Reset when the
    /// selected output tab changes; clamped to the preview's page count.
    pub preview_page: usize,
    /// Current page of the Settings → Display manuscript preview.
    pub settings_preview_page: usize,
    pub selected: Option<String>,
    pub selected_block: usize,
    pub block_focus: Option<usize>,
    /// A document whose title field should take the keyboard on its next draw
    /// (a new, still unnamed chapter).
    pub title_focus: Option<String>,
    /// Set by the Paged view when a paragraph is clicked: the editor opens that
    /// document in Continuous with the caret there, then clears it.
    pub caret_request: Option<CaretRequest>,
    pub inspector_tab: InspectorTab,
    /// Undo and redo for the selected document's text (see `history.rs`).
    pub history: crate::history::History,
    /// A burst of typing is open and needs a repaint to close on a pause.
    history_pending: bool,
    /// Typing and reading time, noted as the writer works (see `activity.rs`).
    activity: crate::activity::ActivityTracker,
    /// The detailed statistics window.
    pub stats: crate::ui::stats_window::StatsState,
    /// Asking whether to save before the window closes.
    quit_prompt: bool,
    /// The writer has decided (or nothing needs asking): let the window close.
    allow_close: bool,
    /// Close once the Save As the quit prompt started has succeeded.
    quit_after_save: bool,
    /// A safety copy of this unsaved project is on disk (`recovery.rs`).
    recovery_written: bool,
    last_recovery: Option<Instant>,
    /// Unsaved work found from a previous run, waiting for an answer.
    #[cfg(not(target_arch = "wasm32"))]
    recovery_offer: Option<Box<crate::recovery::Found>>,
    pub collapsed: HashSet<String>,
    pub search_page: ui::views::search::SearchPage,
    pub find_bar: ui::find_bar::FindBar,
    pub focus_mode: bool,
    /// The writing page stays open in a side panel while another page is
    /// shown (the top-bar "Pin writing" button).
    pub pin_writing: bool,
    pub snapshot_name: String,
    pub checkpoint_label: String,
    pub selected_research: Option<String>,
    pub selected_item: Option<String>,
    /// Raw text of the database Tags field for `database_tags_id`. Keeping the
    /// unparsed text in view state stops a trailing comma or space being
    /// normalised away while the writer is still typing.
    pub database_tags_id: Option<String>,
    pub database_tags_text: String,
    pub toast: Option<Toast>,
    pub show_about: bool,
    pub updater: crate::update::Updater,
    pub show_new_project: bool,
    /// The first-launch "choose your language" question.
    pub show_language_picker: bool,
    picker_choice: Option<String>,
    /// The welcome project is open and nothing has been done to it, so a change
    /// of language can swap it for the same project in the new language.
    showing_welcome: bool,
    pub new_project_title: String,
    pub new_project_kind: ProjectKind,
    pub cmd_name: String,
    pub cmd_payload: String,
    pub cmd_output: String,
    pub cmd_selected: usize,
    pub path_dialog: Option<PathDialog>,
    /// Browser version: when unsaved edits were first noticed, for the autosave.
    #[cfg(target_arch = "wasm32")]
    web_dirty_since: Option<Instant>,
    /// The import review window, while it is open.
    pub import_review: Option<crate::ui::import_review::ImportReview>,
    pub path_draft: String,
    pub new_character: Option<NewCharacterState>,
    pub image_insert: Option<ImageInsertState>,
    pub picture_menu: Option<PictureMenu>,
    pub image_textures: HashMap<String, egui::TextureHandle>,
    /// Pictures that could not be read, so they are not retried every frame.
    pub image_failed: HashSet<String>,
    pub diff: Option<DiffState>,
    pub outline_filter: usize,
    pub screenshot: Option<PathBuf>,
    pub frame_no: u32,
    pub screenshot_requested: bool,
    /// Text zoom for the writing surface. Multiplies the prose type size and
    /// the screenplay element sizes; `−` / `+` in the editor toolbar change it
    /// within `0.7..=1.6`.
    pub editor_zoom: f32,
    /// Corkboard card scale. 1.0 is the default card width; the `−` / `+`
    /// controls in the corkboard header change it within `0.6..=1.6`.
    pub corkboard_zoom: f32,
    /// What the config file last held, so changes can be saved once they settle.
    settings_saved: portmanteau_core::AppSettings,
    settings_changed_at: Option<Instant>,
    pub spell: portmanteau_core::spell::SpellChecker,
    pub show_spelling: bool,
}

/// The project to open at launch. `wanted` is the project the writer left open
/// (if any); when there is none, or it can no longer be opened, the app opens
/// the welcome project, or the Salt Road demonstration when `repeatable`
/// (screenshots and tests).
fn startup_workspace(
    wanted: Option<&str>,
    repeatable: bool,
    language: &crate::i18n::Language,
) -> (Workspace, Option<String>) {
    let welcome = || Workspace::welcome_with(&|english| language.welcome_text(english));
    match wanted {
        Some(path) => match Workspace::open(Path::new(path)) {
            Ok(ws) => (ws, None),
            Err(error) => {
                let mut ws = welcome();
                ws.last_message = crate::i18n::trf("Could not reopen {path}; opened the welcome project instead", &[("path", path.to_string())]);
                (ws, Some(error))
            }
        },
        None if repeatable => (Workspace::demo(), None),
        None => (welcome(), None),
    }
}

impl PortmanteauApp {
    pub fn new(screenshot: Option<PathBuf>) -> Self {
        let mut settings = crate::settings::load_settings();
        // Screenshot runs never write the writer's configuration back, and the
        // test suite never reads their theme or language choice.
        #[cfg(not(target_arch = "wasm32"))]
        crate::settings::set_read_only(screenshot.is_some());
        if cfg!(test) {
            settings.theme = "light".into();
            settings.interface_language = "en".into();
            settings.language = "en_US".into();
            settings.paged_view = false;
            settings.show_binder = true;
            settings.show_inspector = true;
        }
        // Themes: tests and screenshots see only the built-ins, so they stay
        // repeatable whatever is in this machine's themes folder.
        #[cfg(not(target_arch = "wasm32"))]
        let (themes, theme_problems) = if cfg!(test) || screenshot.is_some() {
            (crate::theme::builtin_themes(), Vec::new())
        } else {
            crate::theme::files::load_all(&crate::theme::files::themes_dir())
        };
        #[cfg(target_arch = "wasm32")]
        let (themes, theme_problems) = (crate::theme::builtin_themes(), Vec::<String>::new());
        // Interface language: tests and screenshots see only the built-ins.
        let (languages, language_problems) = if cfg!(test) || screenshot.is_some() {
            (crate::i18n::builtin_languages(), Vec::new())
        } else {
            crate::i18n::files::load_all(&crate::i18n::files::languages_dir())
        };
        // PORTMANTEAU_LANG picks a language for a screenshot (a development aid).
        let wanted_language = std::env::var("PORTMANTEAU_LANG").ok().filter(|_| screenshot.is_some());
        let wanted_language = wanted_language.as_deref().unwrap_or(&settings.interface_language).to_string();
        let wanted_language = if languages.iter().any(|l| l.code == wanted_language) { wanted_language } else { "en".to_string() };
        if let Some(language) = languages.iter().find(|l| l.code == wanted_language) {
            crate::i18n::activate(language);
        }
        settings.interface_language = wanted_language;
        // First launch: use the system's language when the app has it, else ask.
        let mut ask_language = false;
        if !settings.language_chosen && !cfg!(test) && screenshot.is_none() {
            match crate::i18n::system_locale().and_then(|l| crate::i18n::match_locale(&languages, &l).map(|l| l.code.clone())) {
                Some(code) => {
                    if let Some(dictionary) = crate::spellcheck::for_interface(&code, &settings.language) {
                        settings.language = dictionary.into();
                    }
                    settings.interface_language = code;
                    settings.language_chosen = true;
                }
                None => ask_language = true,
            }
            if let Some(language) = languages.iter().find(|l| l.code == settings.interface_language) {
                crate::i18n::activate(language);
            }
        }
        // PORTMANTEAU_LANGUAGE_PICKER=1 shows the first-launch question (a development aid).
        if screenshot.is_some() && std::env::var("PORTMANTEAU_LANGUAGE_PICKER").is_ok() {
            ask_language = true;
        }
        // PORTMANTEAU_THEME picks a theme for a screenshot (a development aid).
        let wanted_theme = std::env::var("PORTMANTEAU_THEME").ok().filter(|_| screenshot.is_some());
        let wanted_theme = wanted_theme.as_deref().unwrap_or(&settings.theme);
        // A theme that no longer exists (its file was deleted) falls back to Light.
        let wanted_theme = if themes.iter().any(|t| t.id == wanted_theme) { wanted_theme.to_string() } else { "light".to_string() };
        if let Some(theme) = themes.iter().find(|t| t.id == wanted_theme) {
            crate::theme::activate(theme);
        }
        settings.theme = wanted_theme;
        // Reopen the project the writer left open. A first launch, or a last
        // project that can no longer be found, opens the welcome project
        // (instructions and a small sample of everything, held in memory).
        // Screenshots and the test suite start from the Salt Road demonstration
        // project instead, so they stay repeatable whatever is on this machine.
        // PORTMANTEAU_PROJECT opens a given project even for a screenshot (a
        // development aid, like PORTMANTEAU_VIEW); "welcome" shows the welcome project.
        let dev_project = std::env::var("PORTMANTEAU_PROJECT").ok();
        let repeatable = cfg!(test) || (screenshot.is_some() && dev_project.is_none());
        let wanted = (!cfg!(test) && (screenshot.is_none() || dev_project.is_some()))
            .then(|| dev_project.as_deref().or(settings.last_project.as_deref()))
            .flatten()
            .filter(|path| *path != "welcome")
            .map(str::to_string);
        let startup_language = languages
            .iter()
            .find(|l| l.code == settings.interface_language)
            .cloned()
            .unwrap_or_else(crate::i18n::Language::english);
        let (ws, startup_error) = startup_workspace(wanted.as_deref(), repeatable, &startup_language);
        let showing_welcome = ws.log.first().is_some_and(|l| l == "Opened the welcome project");
        let selected = ws
            .project
            .documents
            .iter()
            .find(|d| d.title.starts_with("Chapter One") || d.title.starts_with("Start here"))
            .map(|d| d.id.clone())
            .or_else(|| ws.project.documents.iter().find(|d| d.kind == DocKind::Chapter).map(|d| d.id.clone()));
        let selected = std::env::var("PORTMANTEAU_DOC")
            .ok()
            .and_then(|needle| {
                let needle = needle.to_lowercase();
                ws.project
                    .documents
                    .iter()
                    .find(|d| d.title.to_lowercase().contains(&needle))
                    .map(|d| d.id.clone())
            })
            .or(selected);
        let selected_item = ws.project.items.first().map(|c| c.id.clone());
        let selected_research = ws.project.research_docs().first().map(|d| d.id.clone());
        let collapsed = HashSet::new();
        let mut spell = crate::spellcheck::load(&settings.language);
        spell.set_custom(settings.custom_words.clone());
        let compile_format = ExportKind::all()
            .into_iter()
            .find(|kind| kind.short() == settings.compile_format)
            .unwrap_or(ExportKind::Pdf);
        let start_paged = settings.paged_view;
        let editor_zoom = settings.editor_zoom.clamp(0.7, 1.6);
        let corkboard_zoom = settings.corkboard_zoom.clamp(0.6, 1.6);
        let settings_saved = settings.clone();
        let import_prefs = settings.import.clone();
        let mut app = Self {
            ws,
            settings,
            settings_saved,
            settings_changed_at: None,
            view: initial_view(),
            compile_format,
            // Development aid: PORTMANTEAU_COMPILE_SECTION=layout|styles.
            compile_section: match std::env::var("PORTMANTEAU_COMPILE_SECTION").as_deref() {
                Ok("layout") => CompileSection::Layout,
                Ok("styles") => CompileSection::Styles,
                _ => CompileSection::Contents,
            },
            settings_tab: std::env::var("PORTMANTEAU_SETTINGS_TAB").ok().and_then(|v| v.parse().ok()).filter(|_| screenshot.is_some()).unwrap_or(0),
            themes,
            theme_problems,
            languages,
            language_problems,
            theme_adjust: None,
            // Development aid, like PORTMANTEAU_VIEW: open Write in Paged mode.
            write_mode: if std::env::var("PORTMANTEAU_PAGED").is_ok() || start_paged {
                WriteMode::Paged
            } else {
                WriteMode::Continuous
            },
            paged_page: 1,
            preview_page: std::env::var("PORTMANTEAU_PREVIEW_PAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(0),
            settings_preview_page: 0,
            selected,
            selected_block: 0,
            block_focus: None,
            title_focus: None,
            caret_request: None,
            inspector_tab: InspectorTab::Document,
            history: crate::history::History::default(),
            history_pending: false,
            activity: crate::activity::ActivityTracker::default(),
            stats: Default::default(),
            // Development aid: PORTMANTEAU_QUIT_PROMPT=1 shows the quit question.
            quit_prompt: std::env::var("PORTMANTEAU_QUIT_PROMPT").is_ok(),
            allow_close: false,
            quit_after_save: false,
            recovery_written: false,
            last_recovery: None,
            #[cfg(not(target_arch = "wasm32"))]
            recovery_offer: if !cfg!(test) && screenshot.is_none() {
                crate::recovery::find(&crate::recovery::folder()).map(Box::new)
            } else {
                None
            },
            collapsed,
            // Development aid: PORTMANTEAU_FIND=text opens the editor's find bar with that text.
            find_bar: {
                let mut bar = ui::find_bar::FindBar::default();
                if let Ok(text) = std::env::var("PORTMANTEAU_FIND") {
                    bar.open = true;
                    bar.query = text;
                    bar.show_replace = true;
                }
                bar
            },
            // Development aid: PORTMANTEAU_SEARCH=text opens the Search page with that query.
            search_page: {
                let mut page = ui::views::search::SearchPage::default();
                if let Ok(text) = std::env::var("PORTMANTEAU_SEARCH") {
                    page.query = text;
                    page.show_replace = true;
                }
                page
            },
            focus_mode: std::env::var("PORTMANTEAU_FOCUS").is_ok(),
            pin_writing: std::env::var("PORTMANTEAU_PIN").is_ok(),
            snapshot_name: String::new(),
            checkpoint_label: String::new(),
            selected_research,
            selected_item,
            database_tags_id: None,
            database_tags_text: String::new(),
            toast: None,
            // Development aid: PORTMANTEAU_ABOUT=1 opens the About window in a screenshot.
            show_about: screenshot.is_some() && std::env::var("PORTMANTEAU_ABOUT").is_ok(),
            updater: crate::update::Updater::default(),
            show_new_project: false,
            show_language_picker: ask_language,
            picker_choice: None,
            showing_welcome,
            new_project_title: String::new(),
            new_project_kind: ProjectKind::Novel,
            cmd_name: "project.info".into(),
            cmd_payload: "{}".into(),
            cmd_output: String::new(),
            cmd_selected: 0,
            path_dialog: None,
            #[cfg(target_arch = "wasm32")]
            web_dirty_since: None,
            // Development aid, like PORTMANTEAU_VIEW: open the import review on a file.
            import_review: std::env::var("PORTMANTEAU_IMPORT")
                .ok()
                .map(|path| crate::ui::import_review::ImportReview::for_path(&import_prefs, &path)),
            path_draft: String::new(),
            new_character: None,
            image_insert: None,
            picture_menu: None,
            image_textures: HashMap::new(),
            image_failed: HashSet::new(),
            diff: None,
            outline_filter: 0,
            screenshot,
            frame_no: 0,
            screenshot_requested: false,
            editor_zoom,
            corkboard_zoom,
            spell,
            show_spelling: false,
        };
        // Development aid: PORTMANTEAU_STATS=overview|charts|documents|style|goals
        // opens the statistics window on that tab.
        if let Ok(tab) = std::env::var("PORTMANTEAU_STATS") {
            use crate::ui::stats_window::StatsTab;
            app.stats.open = true;
            app.stats.tab = match tab.as_str() {
                "charts" => StatsTab::Charts,
                "documents" => StatsTab::Documents,
                "style" => StatsTab::Style,
                "goals" => StatsTab::Goals,
                _ => StatsTab::Overview,
            };
        }
        // Development aid: open the first available comparison so the diff
        // screen can be reviewed (and screenshotted) without clicking.
        if std::env::var("PORTMANTEAU_DIFF").is_ok() {
            if let Some((doc_id, snap_id)) = app.ws.project.documents.iter().find_map(|d| {
                d.snapshots
                    .first()
                    .map(|s| (d.id.clone(), s.id.clone()))
            }) {
                app.open_diff(&doc_id, &snap_id);
            }
        }
        if let Some(error) = startup_error {
            app.toast(tr("Could not reopen your last project"), error, ToastKind::Error);
        }
        app
    }

    pub fn current_doc(&self) -> Option<&portmanteau_core::Document> {
        self.selected
            .as_ref()
            .and_then(|id| self.ws.project.document(id))
    }

    /// Switch the interface language and remember the choice.
    pub fn choose_language(&mut self, code: &str) {
        let Some(language) = self.languages.iter().find(|l| l.code == code) else { return };
        crate::i18n::activate(language);
        let language = language.clone();
        self.settings.interface_language = code.to_string();
        self.settings.language_chosen = true;
        // The spelling dictionary follows the interface language when there is one.
        if let Some(dictionary) = crate::spellcheck::for_interface(code, &self.settings.language) {
            self.set_spell_language(dictionary);
        }
        let _ = crate::settings::save_settings(&self.settings);
        // An untouched welcome project is rebuilt in the new language.
        if self.showing_welcome && !self.ws.dirty && self.ws.path.is_none() {
            let view = self.view;
            self.install_workspace(Workspace::welcome_with(&|english| language.welcome_text(english)));
            self.view = view;
            self.showing_welcome = true;
        }
    }

    /// Switch the interface theme and remember the choice.
    pub fn choose_theme(&mut self, ctx: &egui::Context, id: &str) {
        let Some(theme) = self.themes.iter().find(|t| t.id == id) else { return };
        crate::theme::activate(theme);
        crate::theme::apply_style(ctx);
        self.settings.theme = id.to_string();
        let _ = crate::settings::save_settings(&self.settings);
    }

    pub fn toast(&mut self, message: impl Into<String>, detail: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            detail: detail.into(),
            at: Instant::now(),
            kind,
            link: None,
        });
    }

    /// A notice that names a file and opens it when clicked.
    pub fn toast_with_file(&mut self, message: impl Into<String>, path: std::path::PathBuf, kind: ToastKind) {
        self.toast(message, short_path(&path), kind);
        if let Some(toast) = self.toast.as_mut() {
            toast.link = Some(path);
        }
    }

    /// Switch the spelling dictionary and remember the choice as a global
    /// default.
    pub fn set_spell_language(&mut self, language: &str) {
        self.settings.language = language.to_string();
        self.spell = crate::spellcheck::load(&self.settings.language);
        self.spell.set_custom(self.settings.custom_words.clone());
        let _ = crate::settings::save_settings(&self.settings);
    }

    /// Add a word to the global personal dictionary. The word is normalised and
    /// deduplicated, then saved with the other defaults.
    pub fn add_to_dictionary(&mut self, word: &str) {
        let word = portmanteau_core::spell::normalise(word);
        if word.is_empty() {
            return;
        }
        if !self.settings.custom_words.contains(&word) {
            self.settings.custom_words.push(word.clone());
        }
        self.spell.add_custom(&word);
        let _ = crate::settings::save_settings(&self.settings);
    }

    pub fn open_doc(&mut self, id: String) {
        self.selected = Some(id);
        self.selected_block = 0;
        self.view = View::Write;
    }

    /// Build a line-level comparison between a saved snapshot and the current
    /// document. The same operation is available as `snapshot.diff` to agents.
    pub fn open_diff(&mut self, doc_id: &str, snap_id: &str) {
        let response = self.ws.execute("snapshot.diff", serde_json::json!({"document_id": doc_id, "id": snap_id}));
        if !response.ok {
            return;
        }
        let data = &response.data;
        let text = |key: &str| data[key].as_str().unwrap_or_default().to_string();
        let count = |key: &str| data[key].as_u64().unwrap_or(0);
        let Ok(lines) = serde_json::from_value(data["lines"].clone()) else { return };
        self.diff = Some(DiffState {
            doc_id: doc_id.to_string(),
            doc_title: text("document"),
            snapshot_id: text("snapshot_id"),
            snapshot_name: text("snapshot"),
            created: text("created"),
            added: count("added") as usize,
            removed: count("removed") as usize,
            words_before: count("words_before") as u32,
            words_after: count("words_after") as u32,
            lines,
        });
    }

    /// Reorder the open document among its siblings. Returns true when the
    /// document actually moved.
    pub fn move_selected(&mut self, direction: i32) -> bool {
        let Some(id) = self.selected.clone() else {
            return false;
        };
        if self.ws.project.move_document(&id, direction) {
            self.ws.dirty = true;
            true
        } else {
            false
        }
    }

    fn save_project(&mut self) {
        match self.ws.save(None) {
            Ok(msg) => self.toast(tr("Project saved"), msg, ToastKind::Ok),
            Err(e) => self.toast(tr("Could not save"), e, ToastKind::Error),
        }
    }

    /// Select a document (or none) and reset the per-document editing state.
    pub fn select_doc(&mut self, id: Option<String>) {
        self.selected = id;
        self.selected_block = 0;
        self.block_focus = None;
    }

    /// Add a document under `parent` (`None`: the top of the Draft) the way the
    /// "new chapter" buttons do: a chapter for books, a scene for scripts,
    /// selected and ready to type in.
    pub(crate) fn new_document(&mut self, parent: Option<String>) {
        let parent = parent.or_else(|| self.ws.project.new_document_home(self.selected.as_deref()));
        let is_script = matches!(
            self.ws.project.kind,
            ProjectKind::Film | ProjectKind::Television | ProjectKind::Theatre
        );
        // The title starts empty: the field shows "Untitled chapter" as a hint
        // and the writer types the real name straight away.
        let (kind, medium) = if is_script {
            ("Scene", "Screenplay")
        } else {
            ("Chapter", "Prose")
        };
        let mut payload = serde_json::json!({"title": "", "kind": kind, "medium": medium});
        if let Some(parent) = parent {
            payload["parent"] = parent.into();
        }
        let response = self.ws.execute("document.create", payload);
        let Some(id) = response.data["id"].as_str().filter(|_| response.ok).map(str::to_string) else {
            self.toast(tr("Could not add the document"), response.message, ToastKind::Error);
            return;
        };
        if is_script {
            if let Some(doc) = self.ws.project.document_mut(&id) {
                doc.set_script_blocks(vec![portmanteau_core::Block::new(
                    ElementKind::SceneHeading,
                    "INT. LOCATION — DAY",
                )]);
            }
        }
        let title = self
            .ws
            .project
            .document(&id)
            .map(crate::ui::display_title)
            .unwrap_or_default();
        self.select_doc(Some(id.clone()));
        if is_script {
            self.block_focus = Some(0);
        } else {
            self.title_focus = Some(id);
        }
        self.toast(tr("New document"), crate::i18n::trf("{title} added to the binder", &[("title", title)]), ToastKind::Ok);
    }

    pub(crate) fn new_chapter(&mut self) {
        self.new_document(None);
    }

    /// Save a version of the open document under the name typed in the Versions tab.
    pub(crate) fn take_snapshot(&mut self) {
        let Some(id) = self.selected.clone() else { return };
        let name = if self.snapshot_name.trim().is_empty() {
            crate::i18n::trf("Snapshot · {date}", &[("date", chrono::Local::now().format("%d %b %H:%M").to_string())])
        } else {
            self.snapshot_name.clone()
        };
        let response = self.ws.execute(
            "document.snapshot",
            serde_json::json!({"id": id, "name": name, "note": "Manual snapshot from the desktop"}),
        );
        if response.ok {
            self.snapshot_name.clear();
            self.toast(tr("Version saved"), name, ToastKind::Ok);
        }
    }

    /// Roll a document back to one of its saved versions.
    pub(crate) fn restore_snapshot(&mut self, doc_id: &str, snap_id: &str) {
        let name = self
            .ws
            .project
            .document(doc_id)
            .and_then(|d| d.snapshots.iter().find(|s| s.id == snap_id))
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let response = self.ws.execute("snapshot.restore", serde_json::json!({"document_id": doc_id, "id": snap_id}));
        if response.ok {
            self.selected = Some(doc_id.to_string());
            self.toast(
                tr("Version restored"),
                crate::i18n::trf("Replaced with “{name}”", &[("name", name)]),
                ToastKind::Info,
            );
        }
    }

    fn checkpoint(&mut self, label: Option<String>) {
        let label = label.unwrap_or_else(|| {
            if self.checkpoint_label.trim().is_empty() {
                crate::i18n::trf("Checkpoint · {date}", &[("date", chrono::Local::now().format("%d %b %H:%M").to_string())])
            } else {
                self.checkpoint_label.clone()
            }
        });
        self.ws.project.checkpoint(label.clone(), "manual");
        self.ws.dirty = true;
        self.checkpoint_label.clear();
        self.toast(tr("Project checkpoint saved"), label, ToastKind::Ok);
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("topbar")
            .exact_size(54.0)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .stroke(Stroke::new(1.0, BORDER()))
                    .inner_margin(Margin::symmetric(14, 9)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(7), ACCENT());
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "S",
                        serif(18.0),
                        ON_ACCENT(),
                    );
                    ui.add_space(3.0);
                    ui.label(RichText::new(tr("Portmanteau")).font(serif(19.0)).color(TEXT()));
                    ui.add_space(10.0);

                    self.menus(ui);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.updater.badge(ui, &self.settings.updates);
                        ui.add_space(8.0);
                        let kind = self.compile_format;
                        if ui::views::quiet_button(ui, tr("Compile"))
                            .on_hover_text(crate::i18n::trf("Compile {format} again with its last settings", &[("format", kind.label().to_string())]))
                            .clicked()
                        {
                            ui::views::compile::compile_with_last_settings(self);
                        }
                        ui.add_space(8.0);
                        crate::ui::stats_window::top_bar_meter(self, ui);
                        ui.add_space(10.0);
                        if self.view != View::Write {
                            let (label, hint) = if self.pin_writing {
                                (tr("Unpin writing"), tr("Close the writing page beside this one"))
                            } else {
                                (tr("Pin writing"), tr("Keep the writing page open beside this one"))
                            };
                            if ui::views::quiet_button(ui, label).on_hover_text(hint).clicked() {
                                self.pin_writing = !self.pin_writing;
                            }
                        }
                    });
                });
            });
    }

    /// Focus mode replaces the normal chrome with one slim bar. It changes
    /// nothing about the document; the editor keeps its own state and layout
    /// rules.
    fn focus_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("focusbar")
            .exact_size(38.0)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .stroke(Stroke::new(1.0, BORDER()))
                    .inner_margin(Margin::symmetric(14, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(&self.ws.project.title)
                            .font(serif(13.0))
                            .color(MUTED()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let exit = egui::Button::new(
                            RichText::new(tr("Exit focus")).font(ui_body()).color(MUTED()),
                        )
                        .fill(RAISED())
                        .corner_radius(CornerRadius::same(5));
                        if ui
                            .add(exit)
                            .on_hover_text(tr("Restore the full workspace (F11)"))
                            .clicked()
                        {
                            self.focus_mode = false;
                        }
                        if let Some(doc) = self.current_doc() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(crate::i18n::trf("{title} · {count} words", &[("title", doc.title.clone()), ("count", doc.words().to_string())]))
                                    .font(ui_body())
                                    .color(MUTED()),
                            );
                        }
                    });
                });
            });
    }

    /// File › Export project as zip…: the project as it is now, with its
    /// attachments, in one file (a backup, or to send to someone).
    #[cfg(not(target_arch = "wasm32"))]
    fn export_project_zip(&mut self) {
        let name = format!("{}.portmanteau.zip", portmanteau_api::storage::slugify(&self.ws.project.title));
        let Some(path) = crate::platform::FileDialog::new()
            .set_title(tr("Export project as zip"))
            .set_file_name(name)
            .add_filter(tr("Zip file"), &["zip"])
            .save_file()
        else {
            return;
        };
        let res = self.ws.execute("project.pack", serde_json::json!({"path": path.display().to_string()}));
        if res.ok {
            self.toast(tr("Project exported"), path.display().to_string(), ToastKind::Ok);
        } else {
            self.toast(tr("Could not export the project"), res.message, ToastKind::Error);
        }
    }

    /// File › Open project zip…: unpack a project zip into a new folder and open it.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_project_zip(&mut self) {
        let Some(zip) = crate::platform::FileDialog::new()
            .set_title(tr("Open project zip"))
            .add_filter(tr("Zip file"), &["zip"])
            .pick_file()
        else {
            return;
        };
        let stem = zip
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
            .trim_end_matches(".zip")
            .trim_end_matches(".portmanteau")
            .to_string();
        let mut dialog = crate::platform::FileDialog::new()
            .set_title(tr("Unpack into a new project folder"))
            .set_file_name(format!("{stem}.portmanteau"));
        if let Some(dir) = zip.parent() {
            dialog = dialog.set_directory(dir);
        }
        let Some(folder) = dialog.save_file() else { return };
        self.adopt_workspace(Workspace::open_zip(&zip, &folder), &folder);
    }

    /// An update was installed: save the open project and start the new
    /// version in this one's place. If the project can't be saved, stay open
    /// and say so rather than risk the writer's work.
    fn restart_after_update(&mut self, ctx: &egui::Context) {
        let Some(program) = self.updater.restart.take() else { return };
        // Unsaved changes are kept in the safety copy and offered back when the
        // new version starts; the project's folder is not written here.
        #[cfg(not(target_arch = "wasm32"))]
        let saved = !self.ws.dirty || crate::recovery::write(&crate::recovery::folder(), &self.ws).is_ok();
        #[cfg(target_arch = "wasm32")]
        let saved = !self.ws.dirty;
        let _ = crate::settings::save_settings(&self.settings);
        if saved && std::process::Command::new(&program).spawn().is_ok() {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            self.updater.install = crate::update::InstallState::Installed { restart_blocked: true };
        }
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        let menu_text = |s: &str| RichText::new(s).font(ui_body()).color(MUTED());
        ui.menu_button(menu_text(tr("File")), |ui| {
            if ui.button(tr("New project…")).clicked() {
                self.new_project_title.clear();
                self.show_new_project = true;
                ui.close();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button(tr("Save project")).clicked() {
                self.save_project();
                ui.close();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button(tr("Save project as…")).clicked() {
                self.path_dialog = Some(PathDialog::SaveAs);
                self.path_draft = self
                    .ws
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| crate::settings::default_save_draft(&self.ws.project.title));
                ui.close();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button(tr("Open project…")).clicked() {
                self.path_dialog = Some(PathDialog::Open);
                self.path_draft = self
                    .ws
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                ui.close();
            }
            if ui.button(tr("Open project zip…")).clicked() {
                ui.close();
                self.open_project_zip();
            }
            if ui.button(tr("Export project as zip…")).clicked() {
                ui.close();
                self.export_project_zip();
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let recent = self.settings.recent_projects.clone();
                ui.add_enabled_ui(!recent.is_empty(), |ui| {
                    ui.menu_button(tr("Open recent"), |ui| {
                        for path in &recent {
                            if ui.button(short_path(Path::new(path))).clicked() {
                                self.open_project_path(Path::new(path));
                                ui.close();
                            }
                        }
                    });
                });
            }
            // Import reads from a file path, so it waits for the browser's own
            // file handling (docs/release-and-updates-plan.md, phase 4).
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button(tr("Import Fountain, FDX, DOCX or Text…")).clicked() {
                self.import_review = Some(crate::ui::import_review::ImportReview::new(&self.settings.import));
                ui.close();
            }
            if ui.button(tr("Save checkpoint")).clicked() {
                self.checkpoint(None);
                ui.close();
            }
            ui.separator();
            if ui.button(tr("Compile & export…")).clicked() {
                self.view = View::Compile;
                ui.close();
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                ui.separator();
                if ui.button(tr("Quit")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        });
        ui.menu_button(menu_text(tr("Edit")), |ui| {
            let ctx = ui.ctx().clone();
            if ui
                .add_enabled(self.can_undo(), egui::Button::new(tr("Undo")).shortcut_text(ctx.format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::Z))))
                .clicked()
            {
                self.step_history(&ctx, true);
                ui.close();
            }
            if ui
                .add_enabled(self.can_redo(), egui::Button::new(tr("Redo")).shortcut_text(ctx.format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z))))
                .clicked()
            {
                self.step_history(&ctx, false);
                ui.close();
            }
            ui.separator();
            if ui.add(egui::Button::new(tr("Search project…")).shortcut_text(ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::F)))).clicked() {
                self.open_search(None);
                ui.close();
            }
            if ui.button(tr("Take snapshot")).clicked() {
                self.take_snapshot();
                ui.close();
            }
            ui.separator();
            if ui.button(tr("Move document up")).clicked() {
                self.move_selected(-1);
                ui.close();
            }
            if ui.button(tr("Move document down")).clicked() {
                self.move_selected(1);
                ui.close();
            }
        });
        ui.menu_button(menu_text(tr("View")), |ui| {
            for v in View::all() {
                if ui.selectable_label(self.view == v, v.label()).clicked() {
                    self.view = v;
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(tr("Writing statistics…")).clicked() {
                self.stats.open = true;
                ui.close();
            }
            // The Command desk is deliberately kept out of the rail and
            // `View::all()`; it is reachable from this menu.
            if ui
                .selectable_label(self.view == View::Agent, View::Agent.label())
                .clicked()
            {
                self.view = View::Agent;
                ui.close();
            }
            ui.separator();
            if ui
                .checkbox(&mut self.settings.show_binder, tr("Show binder"))
                .changed()
            {
                let _ = crate::settings::save_settings(&self.settings);
            }
            if ui
                .checkbox(&mut self.settings.show_inspector, tr("Show inspector"))
                .changed()
            {
                let _ = crate::settings::save_settings(&self.settings);
            }
            ui.separator();
            if ui.add(egui::Button::new(tr("Focus mode")).shortcut_text(ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::NONE, Key::F11)))).clicked() {
                self.focus_mode = !self.focus_mode;
                ui.close();
            }
        });
        ui.menu_button(menu_text(tr("Insert")), |ui| {
            if ui.button(tr("Image…")).clicked() {
                if let Some(id) = self.selected.clone() {
                    if let Some(doc) = self.ws.project.document(&id) {
                        // At the caret if the document has been clicked into, else at the end.
                        let end = doc.content.char_count();
                        let caret = egui::text_edit::TextEditState::load(ui.ctx(), Id::unique(("prose_body", id.as_str())))
                            .and_then(|state| state.cursor.char_range())
                            .map_or(end, |range| range.primary.index.0.min(end));
                        self.image_insert = Some(ImageInsertState {
                            target: RichTextTarget::DocumentBody(id),
                            range: caret..caret,
                            path: String::new(),
                            alt_text: String::new(),
                            caption: String::new(),
                            standalone: true,
                            width: DEFAULT_PICTURE_WIDTH,
                            error: String::new(),
                        });
                    }
                }
                ui.close();
            }
            if ui.button(tr("New chapter")).clicked() {
                self.new_chapter();
                ui.close();
            }
            if ui.button(tr("New research note")).clicked() {
                self.view = View::Research;
                ui.close();
            }
            if ui.button(tr("New character")).clicked() {
                self.view = View::Database;
                ui.close();
            }
        });
        ui.menu_button(menu_text(tr("Help")), |ui| {
            if ui.button(tr("About Portmanteau")).clicked() {
                self.show_about = true;
                ui.close();
            }
            if ui.button(tr("Help and guides…")).clicked() {
                let url = concat!(env!("CARGO_PKG_REPOSITORY"), "/wiki");
                open_url(url);
                self.toast(tr("Help and guides"), url, ToastKind::Info);
                ui.close();
            }
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button(tr("Check for Updates…")).clicked() {
                self.updater.panel_open = true;
                self.updater.start(ui.ctx(), true);
                ui.close();
            }
        });
    }

    fn rail(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("rail")
            .exact_size(62.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(BG())
                    .inner_margin(Margin::symmetric(8, 12)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(2.0);
                    // The brand mark is drawn once, in the top bar; the rail used
                    // to repeat it here.
                    ui.add_space(18.0);
                    for view in View::all() {
                        if view == View::Settings {
                            continue;
                        }
                        let active = self.view == view;
                        if rail_view_button(ui, view, active) {
                            self.view = view;
                        }
                        ui.add_space(2.0);
                    }
                });

                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    // Removed: an "AM" avatar circle that did nothing. It should
                    // become the author's profile (name, byline, default author
                    // for new projects) once the app has a notion of a person;
                    // until then Settings is the only place that applies.
                    // Settings is pinned to the foot of the rail rather than listed
                    // with the workspaces.
                    let active = self.view == View::Settings;
                    if rail_view_button(ui, View::Settings, active) {
                        self.view = View::Settings;
                    }
                });
            });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("statusbar")
            .exact_size(27.0)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .stroke(Stroke::new(1.0, BORDER()))
                    .inner_margin(Margin::symmetric(14, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let color = if self.ws.dirty { ACCENT() } else { SUCCESS() };
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::new(7.0, 7.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.0, color);
                    ui.label(
                        RichText::new(if self.ws.dirty { tr("Unsaved changes") } else { tr("All changes saved") })
                            .font(ui_body())
                            .color(MUTED()),
                    );
                    ui.add_space(8.0);
                    let path = self
                        .ws
                        .path
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| {
                    if cfg!(target_arch = "wasm32") {
                        tr("Saved in this browser · File › Export project as zip… to back up").into()
                    } else if self.showing_welcome {
                        tr("Welcome project · in memory, not saved yet").into()
                    } else {
                        tr("Demonstration project · in memory").into()
                    }
                });
                    ui.label(RichText::new(path).font(mono(10.0)).color(MUTED()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Words only. This bar used to add a page estimate and the
                        // open document's name; the estimate disagreed with the
                        // Compile screen's, and the name is already in the editor.
                        ui.label(
                            RichText::new(crate::i18n::trf("{count} words in the project", &[("count", self.ws.project.words().to_string())]))
                                .font(ui_body())
                                .color(MUTED()),
                        );
                    });
                });
            });
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else { return };
        // A notice with a file in it stays longer, and while the pointer is on it.
        let life = if toast.link.is_some() { Duration::from_secs(12) } else { Duration::from_secs(5) };
        if toast.at.elapsed() > life {
            self.toast = None;
            return;
        }
        let accent = match toast.kind {
            ToastKind::Ok => SUCCESS(),
            ToastKind::Error => DANGER(),
            ToastKind::Info => INFO(),
        };
        let mut open: Option<std::path::PathBuf> = None;
        let mut hovered = false;
        egui::Area::new(Id::unique("toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -42.0))
            .show(ctx, |ui| {
                let shown = Frame::new()
                    .fill(RAISED())
                    .stroke(Stroke::new(1.0, accent.gamma_multiply(0.6)))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(13))
                    .show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.0, accent);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&toast.message).font(ui_body()).color(TEXT()));
                                match &toast.link {
                                    Some(path) => {
                                        let link = ui
                                            .link(RichText::new(&toast.detail).font(ui_body()).color(ACCENT()))
                                            .on_hover_text(tr("Open the file"));
                                        if link.clicked() {
                                            open = Some(path.clone());
                                        }
                                    }
                                    None => {
                                        ui.label(RichText::new(&toast.detail).font(ui_body()).color(MUTED()));
                                    }
                                }
                            });
                        });
                    });
                hovered = shown.response.hovered();
            });
        if let Some(path) = open {
            open_path(&path);
            self.toast = None;
            return;
        }
        if hovered {
            if let Some(toast) = self.toast.as_mut() {
                toast.at = Instant::now();
            }
        }
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    fn modals(&mut self, ctx: &egui::Context) {
        if self.show_new_project {
            let mut open = self.show_new_project;
            egui::Window::new(tr("New project"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .min_width(440.0)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    section_label(ui, tr("Working title"));
                    ui.add(
                        TextEdit::singleline(&mut self.new_project_title)
                            .hint_text(tr("e.g. The Salt Road"))
                            .desired_width(f32::INFINITY)
                            .font(serif(19.0)),
                    );
                    ui.add_space(12.0);
                    section_label(ui, tr("What are you writing?"));
                    ui.horizontal_wrapped(|ui| {
                        for kind in ProjectKind::all() {
                            let selected = self.new_project_kind == kind;
                            let btn = egui::Button::new(
                                RichText::new(kind.label()).font(ui_body())
                                    .color(if selected { ON_ACCENT() } else { TEXT() }),
                            )
                            .fill(if selected { ACCENT() } else { RAISED() })
                            .corner_radius(CornerRadius::same(20));
                            if ui.add(btn).clicked() {
                                self.new_project_kind = kind;
                            }
                        }
                    });
                    ui.add_space(16.0);
                    let ready = !self.new_project_title.trim().is_empty();
                    let btn = egui::Button::new(
                        RichText::new(tr("Create project")).font(ui_body())
                            .color(if ready { ON_ACCENT() } else { MUTED() }),
                    )
                    .fill(if ready { ACCENT() } else { HOVER() })
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(140.0, 32.0));
                    if ui.add_enabled(ready, btn).clicked() {
                        let title = self.new_project_title.trim().to_string();
                        let mut ws = Workspace::new_project(&title, self.new_project_kind);
                        ws.project.styles = self.settings.element_styles_for_new_project();
                        ws.project.style_sheets = self.settings.style_sheets_for_new_project();
                        let parent = ws.project.folder_id("Draft");
                        let id = ws.project.add_document(
                            parent,
                            tr("Chapter One"),
                            DocKind::Chapter,
                            self.new_project_kind.default_medium(),
                        );
                        self.install_workspace(ws);
                        self.select_doc(Some(id));
                        self.show_new_project = false;
                        #[cfg(target_arch = "wasm32")]
                        {
                            self.ws.dirty = true;
                        }
                        self.toast(tr("Project created"), title, ToastKind::Ok);
                    }
                });
            if !open {
                self.show_new_project = false;
            }
        }

        if self.show_language_picker {
            let mut chosen: Option<String> = None;
            let mut picker_choice = self.picker_choice.clone().unwrap_or_else(|| self.settings.interface_language.clone());
            egui::Window::new(tr("Choose your language"))
                .collapsible(false)
                .resizable(false)
                .title_bar(true)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .min_width(340.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(tr("Portmanteau can show its menus and the welcome project in other languages. You can change this at any time in Settings."))
                            .font(ui_body())
                            .color(MUTED()),
                    );
                    ui.add_space(10.0);
                    let selected = self
                        .languages
                        .iter()
                        .find(|l| l.code == picker_choice)
                        .map(|l| l.name.clone())
                        .unwrap_or_default();
                    egui::ComboBox::from_id_salt("first_launch_language")
                        .selected_text(RichText::new(selected).font(ui_body()).color(TEXT()))
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for language in &self.languages {
                                if ui.selectable_label(language.code == picker_choice, &language.name).clicked() {
                                    picker_choice = language.code.clone();
                                }
                            }
                        });
                    ui.add_space(10.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tr("Continue")).font(ui_body()).color(ON_ACCENT()))
                                .fill(ACCENT())
                                .min_size(Vec2::new(ui.available_width(), 30.0)),
                        )
                        .clicked()
                    {
                        chosen = Some(picker_choice.clone());
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr("Your language is missing? Translations are plain files anyone can add; see the project page for how."))
                            .font(ui_small())
                            .color(MUTED()),
                    );
                    if ui.link(env!("CARGO_PKG_REPOSITORY")).clicked() {
                        open_url(env!("CARGO_PKG_REPOSITORY"));
                    }
                });
            // Picking in the list changes the language at once, so the rest of
            // the window can be read in it; Continue closes the window.
            if self.picker_choice.is_none() {
                self.picker_choice = Some(picker_choice.clone());
            } else if self.picker_choice.as_deref() != Some(&picker_choice) {
                self.picker_choice = Some(picker_choice.clone());
                self.choose_language(&picker_choice);
            }
            if let Some(code) = chosen {
                self.choose_language(&code);
                self.show_language_picker = false;
            }
        }

        if self.show_about {
            let mut open = self.show_about;
            egui::Window::new(tr("About Portmanteau"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .min_width(400.0)
                .show(ctx, |ui| {
                    ui.label(RichText::new(tr("Portmanteau")).font(serif(26.0)).color(TEXT()));
                    ui.label(
                        RichText::new(tr("A native writing studio for novels, film, television and theatre."))
                            .font(ui_body())
                            .color(MUTED()),
                    );
                    ui.add_space(10.0);
                    hairline(ui);
                    ui.add_space(10.0);
                    for line in [
                        tr("Binder, corkboard and outline for long-form structure"),
                        tr("Prose and screenplay editors with typed elements"),
                        tr("Research, a story database and structured planning"),
                        tr("Snapshots, checkpoints, version comparison and restore"),
                        tr("PDF, EPUB, DOCX, Final Draft, Fountain, HTML, Markdown and text"),
                        tr("A JSON command API and an MCP server under the desktop UI"),
                    ] {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(5.0, 5.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 2.5, ACCENT());
                            ui.label(RichText::new(line).font(ui_body()).color(TEXT()));
                        });
                    }
                    ui.add_space(10.0);
                    // "{support}" and "{github}" in the sentence become links, so a
                    // translation can put them wherever its grammar needs.
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let sentence = tr("If you find this project useful, please {support} its development, or join us on {github}.");
                        let mut rest = sentence;
                        while !rest.is_empty() {
                            let next = [("{support}", tr("support"), "https://github.com/sponsors/davidroberthoare"), ("{github}", "GitHub", env!("CARGO_PKG_REPOSITORY"))]
                                .into_iter()
                                .filter_map(|(marker, label, url)| rest.find(marker).map(|at| (at, marker, label, url)))
                                .min_by_key(|(at, ..)| *at);
                            match next {
                                Some((at, marker, label, url)) => {
                                    ui.label(RichText::new(&rest[..at]).font(ui_body()).color(TEXT()));
                                    // Bold, underlined and in the accent colour, so it reads as a link without hovering.
                                    let word = RichText::new(label)
                                        .font(egui::FontId::new(14.0, egui::FontFamily::Name("portmanteau-sans-bold".into())))
                                        .underline()
                                        .color(ACCENT());
                                    let response = ui.add(egui::Label::new(word).sense(egui::Sense::click()));
                                    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        open_url(url);
                                    }
                                    rest = &rest[at + marker.len()..];
                                }
                                None => {
                                    ui.label(RichText::new(rest).font(ui_body()).color(TEXT()));
                                    break;
                                }
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(crate::i18n::trf("Version {version} · GPL-3.0-or-later", &[("version", env!("CARGO_PKG_VERSION").to_string())]))
                            .font(mono(10.0))
                            .color(MUTED()),
                    );
                });
            if !open {
                self.show_about = false;
            }
        }

        self.path_modal(ctx);
        self.diff_modal(ctx);
        self.new_character_modal(ctx);
        self.image_insert_modal(ctx);
        self.picture_menu_window(ctx);
    }

    /// The small "New character" form opened from a Character element's
    /// autocomplete. On create the sheet is added to the project and its name
    /// is written into the block that asked for it.
    fn new_character_modal(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.new_character.clone() else {
            return;
        };
        let mut open = true;
        let mut create = false;
        egui::Window::new(tr("New character"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(400.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                section_label(ui, tr("Name"));
                ui.add(
                    TextEdit::singleline(&mut state.name)
                        .hint_text(tr("e.g. Mara Venn"))
                        .desired_width(f32::INFINITY)
                        .font(serif(19.0)),
                );
                ui.add_space(12.0);
                section_label(ui, tr("Role"));
                ui.add(
                    TextEdit::singleline(&mut state.role)
                        .hint_text(tr("Protagonist, ally, antagonist…"))
                        .desired_width(f32::INFINITY)
                        .font(ui_body()),
                );
                ui.add_space(16.0);
                let ready = !state.name.trim().is_empty();
                let btn = egui::Button::new(
                    RichText::new(tr("Create")).font(ui_body())
                        .color(if ready { ON_ACCENT() } else { MUTED() }),
                )
                .fill(if ready { ACCENT() } else { HOVER() })
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(110.0, 30.0));
                if ui.add_enabled(ready, btn).clicked() {
                    create = true;
                }
            });

        if create {
            let name = state.name.trim().to_string();
            let role = state.role.trim().to_string();
            let mut character = DatabaseItem::new(ItemKind::Character, name.clone());
            character.notes.set_plain_text(role, "body");
            // The Database view cycles through six record colours.
            character.color = (self.ws.project.items.len() % 6) as u8;
            self.ws.project.items.push(character);
            self.ws.dirty = true;
            if self.selected.as_deref() == Some(state.doc_id.as_str()) {
                if let Some(doc) = self.ws.project.document_mut(&state.doc_id) {
                    if let Some(paragraph) = doc.content.paragraphs.get_mut(state.block) {
                        *paragraph = portmanteau_core::RichParagraph {
                            style_id: paragraph.style_id.clone(),
                            content: vec![portmanteau_core::InlineContent::Text(
                                portmanteau_core::TextRun::plain(name.clone()),
                            )],
                        };
                    }
                    doc.touch();
                }
                self.selected_block = state.block;
                self.block_focus = Some(state.block);
            }
            self.new_character = None;
            self.toast(tr("Character created"), name, ToastKind::Ok);
            return;
        }

        // Keep the draft while the window is still open.
        if let Some(current) = self.new_character.as_mut() {
            current.name = state.name;
            current.role = state.role;
        }
        if !open {
            self.new_character = None;
        }
    }

    /// The window that opens on a right-click over a picture: the same
    /// controls as the inspector's list, next to the picture itself.
    fn picture_menu_window(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.picture_menu.clone() else {
            return;
        };
        let image = self
            .ws
            .project
            .document(&menu.doc_id)
            .and_then(|doc| doc.content.paragraphs.get(menu.paragraph))
            .and_then(|paragraph| {
                paragraph.content.iter().find_map(|item| match item {
                    portmanteau_core::InlineContent::Image(image) => Some(image.clone()),
                    _ => None,
                })
            });
        let Some(image) = image else {
            self.picture_menu = None;
            return;
        };
        let mut open = true;
        let mut edits = Vec::new();
        egui::Window::new(tr("Picture"))
            .id(Id::unique(("picture_menu", menu.serial)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(menu.pos)
            .default_width(260.0)
            .show(ctx, |ui| {
                edits = crate::ui::inspector::picture_controls(ui, &menu.doc_id, menu.paragraph, &image);
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        for edit in edits {
            let result = self.ws.execute("document.picture", edit);
            if !result.ok {
                self.toast(tr("Picture not changed"), result.message, ToastKind::Error);
            }
        }
        if !open {
            self.picture_menu = None;
        }
    }

    fn image_insert_modal(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.image_insert.clone() else {
            return;
        };
        let mut open = true;
        let mut insert = false;
        let mut cancel = false;
        egui::Window::new(tr("Insert image"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(420.0)
            .show(ctx, |ui| {
                section_label(ui, tr("Image file"));
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut state.path)
                            .hint_text(tr("/path/to/image.png"))
                            .desired_width(ui.available_width() - 90.0),
                    );
                    if ui.button(tr("Browse…")).clicked() {
                        if let Some(file) = crate::platform::FileDialog::new()
                            .set_title(tr("Choose an image"))
                            .add_filter(tr("Pictures"), &["png", "jpg", "jpeg", "gif", "webp"])
                            .pick_file()
                        {
                            state.path = file.display().to_string();
                        }
                    }
                });
                ui.add_space(8.0);
                section_label(ui, tr("Alt text"));
                ui.add(
                    TextEdit::singleline(&mut state.alt_text)
                        .hint_text(tr("Describe the image"))
                        .desired_width(f32::INFINITY),
                );
                ui.checkbox(&mut state.standalone, tr("Place on its own paragraph"));
                ui.add_space(6.0);
                ui.add_enabled_ui(state.standalone, |ui| {
                    section_label(ui, tr("Size on the page"));
                    ui.horizontal(|ui| {
                        for (label, width) in [
                            (tr("Small"), 144.0),
                            (tr("Medium"), DEFAULT_PICTURE_WIDTH),
                            (tr("Large"), 432.0),
                            (tr("Full width"), 468.0),
                        ] {
                            ui.selectable_value(&mut state.width, width, label);
                        }
                    });
                });
                ui.add_space(6.0);
                section_label(ui, tr("Caption (standalone image)"));
                ui.add_enabled(
                    state.standalone,
                    TextEdit::singleline(&mut state.caption)
                        .hint_text(tr("Caption"))
                        .desired_width(f32::INFINITY),
                );
                if !state.error.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new(&state.error).font(ui_small()).color(DANGER()));
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if crate::ui::views::quiet_button(ui, tr("Cancel")).clicked() {
                        cancel = true;
                    }
                    if crate::ui::views::primary_button(ui, tr("Insert image")).clicked() {
                        insert = true;
                    }
                });
            });

        if cancel {
            open = false;
        }
        if !open {
            self.image_insert = None;
            return;
        }
        if insert {
            if let Err(error) = self.insert_image_from_state(&state) {
                state.error = error;
                self.image_insert = Some(state);
            } else {
                self.image_insert = None;
            }
        } else {
            self.image_insert = Some(state);
        }
    }

    /// Copy an image file into the project and describe it.
    fn store_image_file(&mut self, source: &Path, standalone: bool, alt: &str, caption: &str, width: f32) -> Result<portmanteau_core::ImageObject, String> {
        let root = self
            .ws
            .path
            .clone()
            .ok_or_else(|| tr("Save the project before inserting images.").to_string())?;
        if !source.is_file() {
            return Err(tr("Choose an existing image file.").into());
        }
        let (pixel_width, pixel_height) = image::image_dimensions(source)
            .map_err(|error| crate::i18n::trf("Could not read image dimensions: {error}", &[("error", error.to_string())]))?;
        let extension = source
            .extension()
            .and_then(|extension| extension.to_str())
            .filter(|extension| extension.chars().all(|ch| ch.is_ascii_alphanumeric()))
            .ok_or_else(|| tr("The image file needs a normal filename extension.").to_string())?;
        let file_name = format!("{}.{}", portmanteau_core::new_id("img"), extension);
        let image_dir = root.join("assets").join("images");
        std::fs::create_dir_all(&image_dir)
            .map_err(|error| crate::i18n::trf("Could not create the project image folder: {error}", &[("error", error.to_string())]))?;
        std::fs::copy(source, image_dir.join(&file_name))
            .map_err(|error| crate::i18n::trf("Could not copy the image into the project: {error}", &[("error", error.to_string())]))?;
        Ok(image_object(&file_name, pixel_width, pixel_height, standalone, alt, caption, width))
    }

    /// Store pixels (a pasted picture) in the project as a PNG and describe it.
    fn store_image_pixels(&mut self, width: u32, height: u32, rgba: Vec<u8>, standalone: bool) -> Result<portmanteau_core::ImageObject, String> {
        let root = self
            .ws
            .path
            .clone()
            .ok_or_else(|| tr("Save the project before pasting images: they are kept in its folder.").to_string())?;
        let buffer = image::RgbaImage::from_raw(width, height, rgba)
            .ok_or_else(|| tr("The clipboard image did not have the expected size.").to_string())?;
        let file_name = format!("{}.png", portmanteau_core::new_id("img"));
        let image_dir = root.join("assets").join("images");
        std::fs::create_dir_all(&image_dir)
            .map_err(|error| crate::i18n::trf("Could not create the project image folder: {error}", &[("error", error.to_string())]))?;
        image::DynamicImage::ImageRgba8(buffer)
            .save(image_dir.join(&file_name))
            .map_err(|error| crate::i18n::trf("Could not store the image: {error}", &[("error", error.to_string())]))?;
        Ok(image_object(&file_name, width, height, standalone, "", "", DEFAULT_PICTURE_WIDTH))
    }

    fn insert_image_from_state(&mut self, state: &ImageInsertState) -> Result<(), String> {
        let image = self.store_image_file(
            &PathBuf::from(state.path.trim()),
            state.standalone,
            &state.alt_text,
            &state.caption,
            state.width,
        )?;
        self.insert_image_object(&state.target, state.range.clone(), image, state.standalone)
    }

    /// Put a stored image into a text field at `range`.
    fn insert_image_object(
        &mut self,
        target: &RichTextTarget,
        range: std::ops::Range<usize>,
        image: portmanteau_core::ImageObject,
        standalone: bool,
    ) -> Result<(), String> {
        let alt_text = image.alt_text.clone();
        let state = ImageInsertState {
            target: target.clone(),
            range,
            path: String::new(),
            alt_text: alt_text.clone(),
            caption: String::new(),
            standalone,
            width: DEFAULT_PICTURE_WIDTH,
            error: String::new(),
        };
        let sheet = match &state.target {
            RichTextTarget::DocumentBody(doc_id) => self
                .ws
                .project
                .document(doc_id)
                .and_then(|doc| {
                    self.ws
                        .project
                        .style_sheets
                        .iter()
                        .find(|sheet| sheet.id == doc.style_sheet_id)
                        .cloned()
                })
                .unwrap_or_else(|| {
                    portmanteau_core::StyleSheet::novel_prose(&self.ws.project.styles)
                }),
        };
        let content = match &state.target {
            RichTextTarget::DocumentBody(doc_id) => self
                .ws
                .project
                .document_mut(doc_id)
                .map(|doc| {
                    doc.content.insert_image(
                        state.range.clone(),
                        image,
                        state.standalone,
                        &sheet,
                    );
                    doc.touch();
                    &mut doc.content
                }),
        };
        if content.is_none() {
            return Err(tr("The target text field no longer exists.").into());
        }
        self.ws.project.touch();
        self.ws.dirty = true;
        self.toast(tr("Image inserted"), alt_text, ToastKind::Ok);
        Ok(())
    }

    fn diff_modal(&mut self, ctx: &egui::Context) {
        let Some(state) = self.diff.clone() else { return };
        let mut open = true;
        let mut close = false;
        let mut restore = false;
        egui::Window::new(tr("Compare version"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(780.0)
            .max_width(980.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&state.doc_title)
                                .font(serif(20.0))
                                .color(TEXT()),
                        );
                        ui.label(
                            RichText::new(crate::i18n::trf(
                                "{name} · saved {saved} · {before} words then, {after} now",
                                &[
                                    ("name", state.snapshot_name.clone()),
                                    ("saved", state.created.to_string()),
                                    ("before", state.words_before.to_string()),
                                    ("after", state.words_after.to_string()),
                                ],
                            ))
                            .font(ui_small())
                            .color(MUTED()),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr("Close")).clicked() {
                            close = true;
                        }
                        if matches!(state.added + state.removed, 0) {
                            pill(ui, tr("No changes"), SUCCESS(), ACCENT_SOFT());
                        } else {
                            if state.removed > 0 {
                                pill(
                                    ui,
                                    &crate::i18n::trf("−{count} removed", &[("count", state.removed.to_string())]),
                                    DANGER(),
                                    ACCENT_SOFT(),
                                );
                            }
                            if state.added > 0 {
                                pill(
                                    ui,
                                    &crate::i18n::trf("+{count} added", &[("count", state.added.to_string())]),
                                    SUCCESS(),
                                    ACCENT_SOFT(),
                                );
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                hairline(ui);
                ui.add_space(4.0);

                Frame::new()
                    .fill(PAPER())
                    .stroke(Stroke::new(1.0, BORDER()))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("diff_scroll")
                            .auto_shrink([false, false])
                            .max_height(430.0)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if state.lines.is_empty() {
                                    ui.label(
                                        RichText::new(tr("Both versions are empty."))
                                            .font(mono(10.0))
                                            .color(MUTED()),
                                    );
                                }
                                for line in &state.lines {
                                    let (sigil, sigil_color, fill, text_color) = match line.kind {
                                        portmanteau_core::DiffKind::Same => (
                                            " ",
                                            MUTED(),
                                            PAPER(),
                                            if line.text.trim().is_empty() {
                                                MUTED()
                                            } else {
                                                PAPER_TEXT()
                                            },
                                        ),
                                        portmanteau_core::DiffKind::Add => (
                                            "+",
                                            SUCCESS(),
                                            SUCCESS().lerp_to_gamma(PANEL(), 0.85),
                                            TEXT(),
                                        ),
                                        portmanteau_core::DiffKind::Remove => (
                                            "−",
                                            DANGER(),
                                            DANGER().lerp_to_gamma(PANEL(), 0.85),
                                            TEXT(),
                                        ),
                                    };
                                    Frame::new()
                                        .fill(fill)
                                        .inner_margin(Margin::symmetric(4, 1))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(58.0, 14.0),
                                                    Layout::left_to_right(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{:>3} {:>3}",
                                                                line.old_line
                                                                    .map(|n| n.to_string())
                                                                    .unwrap_or_else(|| "·".into()),
                                                                line.new_line
                                                                    .map(|n| n.to_string())
                                                                    .unwrap_or_else(|| "·".into()),
                                                            ))
                                                            .font(mono(8.5))
                                                            .color(if line.kind
                                                                == portmanteau_core::DiffKind::Same
                                                            {
                                                                MUTED()
                                                            } else {
                                                                sigil_color
                                                            }),
                                                        );
                                                    },
                                                );
                                                ui.label(
                                                    RichText::new(sigil)
                                                        .font(mono(10.5))
                                                        .color(sigil_color),
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(if line.text.is_empty() {
                                                            " "
                                                        } else {
                                                            &line.text
                                                        })
                                                        .font(mono(10.0))
                                                        .color(text_color),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                        });
                                }
                            });
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("Restoring replaces the current text with this saved version."))
                            .font(ui_small())
                            .color(MUTED()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr("Restore this version")).clicked() {
                            restore = true;
                            close = true;
                        }
                    });
                });
            });

        if restore {
            self.restore_snapshot(&state.doc_id, &state.snapshot_id);
        }
        if !open || close {
            self.diff = None;
        }
    }

    fn path_modal(&mut self, ctx: &egui::Context) {
        let Some(mode) = self.path_dialog else {
            // Cancelled: the quit that asked for this save is cancelled too.
            self.quit_after_save = false;
            return;
        };
        let mut open = true;
        let mut commit = false;
        let (title, verb, hint) = match mode {
            PathDialog::Open => (
                tr("Open project"),
                tr("Open"),
                tr("Path to a .portmanteau project folder"),
            ),
            PathDialog::SaveAs => (
                tr("Save project as"),
                tr("Save"),
                tr("Where the project folder should live"),
            ),
        };
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(520.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                section_label(ui, tr("Project folder or file"));
                ui.add_space(3.0);
                let resp = ui.add(
                    TextEdit::singleline(&mut self.path_draft)
                        .hint_text(hint)
                        .font(mono(10.5))
                        .desired_width(f32::INFINITY),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    commit = true;
                }
                ui.add_space(4.0);
                if ui
                    .button(tr("Browse…"))
                    .on_hover_text(tr("Choose with the system file dialog"))
                    .clicked()
                {
                    if let Some(chosen) = browse_for(mode, &self.path_draft) {
                        self.path_draft = chosen;
                    }
                }
                ui.add_space(5.0);
                ui.label(
                    RichText::new(match mode {
                        PathDialog::Open => tr("Unsaved changes in the current project are left untouched."),
                        PathDialog::SaveAs => tr("A new copy is written; the open project switches to it."),
                    })
                    .font(ui_small())
                    .color(MUTED()),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let btn = egui::Button::new(
                        RichText::new(verb)
                            .font(ui_body())
                            .color(ON_ACCENT()),
                    )
                    .fill(ACCENT())
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(100.0, 30.0));
                    if ui
                        .add_enabled(!self.path_draft.trim().is_empty(), btn)
                        .clicked()
                    {
                        commit = true;
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.path_dialog = None;
                    }
                });
            });

        if commit {
            match mode {
                PathDialog::Open => {
                    let path = PathBuf::from(self.path_draft.trim());
                    if self.open_project_path(&path) {
                        self.path_dialog = None;
                    }
                }
                PathDialog::SaveAs => {
                    let mut path = PathBuf::from(self.path_draft.trim());
                    if path.extension().is_none() {
                        // A bare name means a folder package, not a legacy
                        // single-file project: "MyBook" -> "MyBook.portmanteau/".
                        path.set_extension("portmanteau");
                    }
                    match self.ws.save(Some(path.clone())) {
                        Ok(msg) => {
                            self.path_dialog = None;
                            self.toast(tr("Project saved"), msg, ToastKind::Ok);
                            if self.quit_after_save {
                                self.quit_after_save = false;
                                self.close_now(ctx);
                            }
                        }
                        Err(e) => {
                            self.toast(tr("Could not save project"), e, ToastKind::Error);
                        }
                    }
                }
            }
        }
        if !open && self.path_dialog.is_some() {
            self.path_dialog = None;
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.view != View::Search {
            // Results are worked out again each time the page is opened.
            self.search_page.stale();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::F)) {
            self.open_search(None);
        }
        // Ctrl/Cmd+F: the find bar over the open document (Ctrl/Cmd+H opens it with Replace).
        let can_find = self.view == View::Write
            && self.write_mode == WriteMode::Continuous
            && self.selected.as_deref().and_then(|id| self.ws.project.document(id)).is_some_and(|d| !d.kind.is_folder());
        if can_find {
            let (find, replace) = ctx.input_mut(|i| {
                (i.consume_key(egui::Modifiers::COMMAND, Key::F), i.consume_key(egui::Modifiers::COMMAND, Key::H))
            });
            if find || replace {
                ui::find_bar::open(self, replace);
            }
        }
        let (save, save_as, open, compile, focus_toggle) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(Key::S),
                i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::S),
                i.modifiers.command && i.key_pressed(Key::O),
                i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::E),
                i.key_pressed(Key::F11),
            )
        });
        #[cfg(not(target_arch = "wasm32"))]
        if save && !save_as {
            self.save_project();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if save_as {
            self.path_dialog = Some(PathDialog::SaveAs);
            self.path_draft = self
                .ws
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| crate::settings::default_save_draft(&self.ws.project.title));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if open {
            self.path_dialog = Some(PathDialog::Open);
            self.path_draft = self
                .ws
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
        }
        if compile {
            self.view = View::Compile;
        }
        if focus_toggle {
            self.focus_mode = !self.focus_mode;
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        self.frame_no = self.frame_no.saturating_add(1);
        ctx.request_repaint();
        if self.frame_no >= 120 && !self.screenshot_requested {
            self.screenshot_requested = true;
            let shot_ctx = ctx.clone();
            ctx.request_screenshot(move |image| {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let [w, h] = image.size;
                let mut rgba = Vec::with_capacity(w * h * 4);
                for px in &image.pixels {
                    let [r, g, b, a] = px.to_array();
                    rgba.extend_from_slice(&[r, g, b, a]);
                }
                match image::save_buffer(&path, &rgba, w as u32, h as u32, image::ColorType::Rgba8) {
                    Ok(_) => eprintln!("screenshot saved to {}", path.display()),
                    Err(e) => eprintln!("could not save screenshot: {e}"),
                }
                shot_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
    }
}

pub(crate) fn slug(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "untitled".into() } else { s }
}

#[cfg(target_arch = "wasm32")]
impl PortmanteauApp {
    /// Reopen the project kept in this browser's storage.
    pub fn restore_from_browser(&mut self, bytes: &[u8]) {
        match Workspace::from_zip_bytes(bytes) {
            Ok(ws) => {
                self.install_workspace(ws);
                self.toast(tr("Welcome back"), tr("Your project was restored from this browser."), ToastKind::Ok);
            }
            Err(e) => self.toast(tr("Could not restore your last project"), e, ToastKind::Error),
        }
    }

    /// File › Open project zip…: pick a zip; it arrives in `web_tick`.
    fn open_project_zip(&mut self) {
        crate::web::request_open();
    }

    /// File › Export project as zip…: download the whole project as one file.
    fn export_project_zip(&mut self) {
        let name = format!("{}.portmanteau.zip", portmanteau_api::storage::slugify(&self.ws.project.title));
        match self.ws.zip_bytes() {
            Ok(bytes) => {
                crate::web::download_file(&name, &bytes, "application/zip");
                self.toast(tr("Project exported"), name, ToastKind::Ok);
            }
            Err(e) => self.toast(tr("Could not export the project"), e, ToastKind::Error),
        }
    }

    /// Each frame in the browser: take a zip the writer picked, and keep the
    /// browser's copy of the project up to date a moment after each change.
    fn web_tick(&mut self, ctx: &egui::Context) {
        if let Some((name, bytes)) = crate::web::take_opened() {
            match Workspace::from_zip_bytes(&bytes) {
                Ok(ws) => {
                    self.install_workspace(ws);
                    self.ws.dirty = true; // so the browser keeps this one from now on
                    self.toast(tr("Project opened"), name, ToastKind::Ok);
                }
                Err(e) => self.toast(tr("Could not open that zip"), e, ToastKind::Error),
            }
        }
        if let Some(Err(e)) = crate::web::take_save_result() {
            self.toast(tr("Could not save in this browser"), e, ToastKind::Error);
        }
        if self.ws.dirty {
            let since = *self.web_dirty_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(1500) {
                match self.ws.zip_bytes() {
                    Ok(bytes) => {
                        crate::web::save(bytes);
                        self.ws.dirty = false;
                    }
                    Err(e) => self.toast(tr("Could not save in this browser"), e, ToastKind::Error),
                }
                self.web_dirty_since = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(1600));
            }
        }
    }
}

impl eframe::App for PortmanteauApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    /// Closing the window must not lose the last couple of seconds of work, or
    /// the preferences that were still settling.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some((doc, typing, reading)) = self.activity.take(Instant::now(), true) {
            self.record_activity(&doc, typing, reading, Default::default());
        }
        // Unsaved changes are never written over the project's folder here; the
        // safety copy keeps them for the next start (the quit question has
        // already removed it if the writer chose not to keep them).
        #[cfg(not(target_arch = "wasm32"))]
        if self.ws.dirty && self.screenshot.is_none() && !cfg!(test) {
            let _ = crate::recovery::write(&crate::recovery::folder(), &self.ws);
        }
        let _ = crate::settings::save_settings(&self.settings);
    }
}

impl PortmanteauApp {
    /// One frame of the whole window. Separate from `eframe::App::ui` so tests
    /// can drive the real thing without an `eframe::Frame`.
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        #[cfg(target_arch = "wasm32")]
        self.web_tick(&ctx);
        crate::ui::editor::shift_return_breaks_line(&ctx);
        self.handle_shortcuts(&ctx);
        self.undo_redo_shortcuts(&ctx);
        if self.view == View::Research {
            // Files and pictures pasted here are attached to the open note.
            ui::views::research::paste_attachments(self, &ctx);
        } else {
            self.paste_image_shortcut(&ctx);
        }
        self.insert_dropped_images(&ctx);
        crate::ui::mention::publish_targets(&ctx, &self.ws.project);
        ctx.data_mut(|data| data.insert_temp(Id::unique("spell-on"), self.settings.spellcheck));
        if let Some(link) = crate::ui::editor::take_clicked_link(&ctx) {
            self.open_link(&link);
        }

        // Update notice: the daily check (never for screenshots or tests) and the panel.
        let may_check = !cfg!(test) && self.screenshot.is_none();
        let mut prefs_changed = self.updater.tick(&ctx, &mut self.settings.updates, may_check);
        let unsaved = self.ws.path.is_none() && self.ws.dirty;
        prefs_changed |= self.updater.panel(&ctx, &mut self.settings.updates, unsaved);
        self.restart_after_update(&ctx);
        if prefs_changed {
            let _ = crate::settings::save_settings(&self.settings);
        }

        let focus = self.focus_mode && self.view == View::Write;
        if focus {
            self.focus_bar(ui);
        } else {
            self.top_bar(ui);
            self.status_bar(ui);
            self.rail(ui);
        }
        self.toast_ui(&ctx);
        crate::ui::stats_window::show(self, &ctx);

        if self.view == View::Write {
            let focus = self.focus_mode;
            if !focus {
                if self.settings.show_binder {
                    self.binder(ui);
                } else {
                    self.binder_stub(ui);
                }
                if self.settings.show_inspector {
                    self.inspector(ui);
                } else {
                    self.inspector_stub(ui);
                }
            }
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BG()))
                .show(ui, |ui| {
                    ui::editor::show(self, ui);
                });
        } else {
            if self.writing_is_pinned() {
                self.pinned_writing(ui);
            }
            egui::CentralPanel::default()
                .frame(Frame::new().fill(BG()))
                .show(ui, |ui| {
                    ui::views::show(self, ui);
                });
        }

        self.modals(&ctx);
        crate::ui::import_review::show(self, &ctx);
        self.track_history(&ctx);
        self.track_activity(&ctx);
        self.persist_session(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.close_guard(&ctx);
            self.quit_dialog(&ctx);
            if !cfg!(test) && self.screenshot.is_none() {
                self.keep_recovery_copy(&ctx, &crate::recovery::folder());
            }
            self.recovery_dialog(&ctx);
        }
        self.screenshot_tick(&ctx);
    }
}

/// How long a preference must hold still before it is written to the config.
const SETTINGS_SETTLE: Duration = Duration::from_millis(500);

impl PortmanteauApp {
    /// Keep what the writer chose (zoom, view mode, Compile format, window
    /// size, the open project) in the config file, so the next session starts
    /// where this one stopped. Written once a change has settled, not on every
    /// frame of a window being dragged.
    fn persist_session(&mut self, ctx: &egui::Context) {
        let kind = self.compile_format;
        self.settings.editor_zoom = self.editor_zoom;
        self.settings.corkboard_zoom = self.corkboard_zoom;
        self.settings.paged_view = self.write_mode == WriteMode::Paged;
        self.settings.compile_format = kind.short().to_string();
        let (fullscreen, maximized) =
            ctx.input(|i| (i.viewport().fullscreen, i.viewport().maximized));
        if fullscreen != Some(true) && maximized != Some(true) {
            if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
                self.settings.window_size = Some([rect.width().round(), rect.height().round()]);
            }
        }
        if let Some(path) = self.ws.path.as_ref().map(|p| p.display().to_string()) {
            if self.settings.last_project.as_deref() != Some(path.as_str()) {
                self.settings.remember_project(&path);
            }
        }
        if self.settings == self.settings_saved {
            self.settings_changed_at = None;
            return;
        }
        let since = *self.settings_changed_at.get_or_insert_with(Instant::now);
        if since.elapsed() >= SETTINGS_SETTLE {
            if crate::settings::save_settings(&self.settings).is_ok() {
                self.settings_saved = self.settings.clone();
            }
            self.settings_changed_at = None;
        } else {
            ctx.request_repaint_after(SETTINGS_SETTLE);
        }
    }

    /// Whether closing the window now would lose work.
    fn has_unsaved_work(&self) -> bool {
        self.ws.dirty
    }

    /// Stop the window closing while there is work that has no home, and ask.
    #[cfg(not(target_arch = "wasm32"))]
    fn close_guard(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() || self.allow_close {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.has_unsaved_work() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_prompt = true;
        }
    }

    fn close_now(&mut self, ctx: &egui::Context) {
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// "Save your work?" before the window closes.
    #[cfg(not(target_arch = "wasm32"))]
    fn quit_dialog(&mut self, ctx: &egui::Context) {
        if !self.quit_prompt {
            return;
        }
        let homeless = self.ws.path.is_none();
        let title = self.ws.project.title.clone();
        let mut save = false;
        let mut quit = false;
        let mut cancel = false;
        egui::Window::new(tr("Save your changes?"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(420.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                let message = if homeless {
                    crate::i18n::trf("“{title}” has not been saved anywhere yet. If you quit without saving, its changes will be lost.", &[("title", title.to_string())])
                } else {
                    crate::i18n::trf("“{title}” has changes that have not been saved to its folder. Quit without saving and they are discarded.", &[("title", title.to_string())])
                };
                ui.label(RichText::new(message).font(ui_body()).color(TEXT()));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui::views::primary_button(ui, if homeless { tr("Save…") } else { tr("Save") }).clicked() {
                        save = true;
                    }
                    if ui::views::quiet_button(ui, tr("Don't save")).clicked() {
                        quit = true;
                    }
                    if ui::views::quiet_button(ui, tr("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }
        if cancel {
            self.quit_prompt = false;
        } else if quit {
            crate::recovery::remove(&crate::recovery::folder(), &self.ws.project.id);
            self.recovery_written = false;
            self.quit_prompt = false;
            self.close_now(ctx);
        } else if save {
            self.quit_prompt = false;
            if homeless {
                self.quit_after_save = true;
                self.path_dialog = Some(PathDialog::SaveAs);
                self.path_draft = crate::settings::default_save_draft(&self.ws.project.title);
            } else {
                match self.ws.save(None) {
                    Ok(_) => {
                        crate::recovery::remove(&crate::recovery::folder(), &self.ws.project.id);
                        self.close_now(ctx);
                    }
                    Err(e) => {
                        self.toast(tr("Could not save"), e, ToastKind::Error);
                        self.quit_prompt = true;
                    }
                }
            }
        }
    }

    /// While a project has unsaved changes, keep a safety copy of it on disk,
    /// refreshed every couple of minutes. The project's own folder is only ever
    /// written by Save. Once it is saved (or has no changes) the copy is removed.
    #[cfg(not(target_arch = "wasm32"))]
    fn keep_recovery_copy(&mut self, ctx: &egui::Context, dir: &Path) {
        if self.ws.dirty {
            let due = self.last_recovery.is_none_or(|t| t.elapsed() >= crate::recovery::EVERY);
            if due {
                self.last_recovery = Some(Instant::now());
                self.recovery_written = crate::recovery::write(dir, &self.ws).is_ok();
            }
            ctx.request_repaint_after(crate::recovery::EVERY);
        } else if self.recovery_written {
            crate::recovery::remove(dir, &self.ws.project.id);
            self.recovery_written = false;
            self.last_recovery = None;
        }
    }

    /// "Bring back unsaved work?" at start-up, when the last run left a copy.
    #[cfg(not(target_arch = "wasm32"))]
    fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(found) = self.recovery_offer.as_ref() else { return };
        let title = found.workspace.project.title.clone();
        let saved = found.saved.clone();
        let has_folder = found.original.is_some();
        let (mut recover, mut discard, mut later) = (false, false, false);
        egui::Window::new(tr("Bring back unsaved work?"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .min_width(420.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(crate::i18n::trf("Portmanteau closed with unsaved changes to “{title}”. A safety copy from {saved} was kept.", &[("title", title.to_string()), ("saved", saved.to_string())]))
                        .font(ui_body())
                        .color(TEXT()),
                );
                ui.label(
                    RichText::new(if has_folder {
                        tr("Bringing it back opens it with those changes, still unsaved; its folder is untouched until you save.")
                    } else {
                        tr("Bringing it back opens it with those changes; use File › Save project as… to keep it.")
                    })
                    .font(ui_small())
                    .color(MUTED()),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui::views::primary_button(ui, tr("Bring it back")).clicked() {
                        recover = true;
                    }
                    if ui::views::quiet_button(ui, tr("Discard it")).clicked() {
                        discard = true;
                    }
                    if ui::views::quiet_button(ui, tr("Decide later")).clicked() {
                        later = true;
                    }
                });
            });
        if recover || discard || later {
            if let Some(found) = self.recovery_offer.take() {
                let found = *found;
                if recover {
                    crate::recovery::remove(&crate::recovery::folder(), &found.project_id);
                    let _ = std::fs::remove_file(&found.zip);
                    self.install_workspace(found.workspace);
                    self.toast(tr("Changes restored"), tr("They are still unsaved: Save to keep them."), ToastKind::Ok);
                } else if discard {
                    crate::recovery::remove(&crate::recovery::folder(), &found.project_id);
                    let _ = std::fs::remove_file(&found.zip);
                } else {
                    crate::recovery::set_aside(&found);
                }
            }
        }
    }

    /// The text field a paste or drop should reach: the document body (or
    /// research note) being written in, and where its caret is. Scripts take no
    /// pictures.
    fn image_target(&self, ctx: &egui::Context) -> Option<(RichTextTarget, std::ops::Range<usize>, Option<Id>)> {
        let doc_id = match self.view {
            View::Research => self.selected_research.clone()?,
            View::Write => self.selected.clone()?,
            _ => return None,
        };
        let doc = self.ws.project.document(&doc_id)?;
        if doc.medium.is_script() || doc.kind.is_folder() {
            return None;
        }
        let ids = [
            Id::unique(("prose_body", doc_id.as_str())),
            Id::unique(("research_body", doc_id.as_str())),
        ];
        let focused = ctx.memory(|memory| memory.focused());
        let field = ids.into_iter().find(|id| focused == Some(*id));
        let probe = field.or_else(|| ids.into_iter().find(|id| egui::text_edit::TextEditState::load(ctx, *id).is_some()));
        let end = doc.content.char_count();
        let caret = probe
            .and_then(|id| egui::text_edit::TextEditState::load(ctx, id))
            .and_then(|state| state.cursor.char_range())
            .map_or(end, |range| range.primary.index.0.min(end));
        Some((RichTextTarget::DocumentBody(doc_id), caret..caret, field))
    }

    /// Ctrl/Cmd+V with a picture on the clipboard puts it in the text at the
    /// caret, as its own paragraph. (egui only passes text through a paste, so
    /// the key itself is watched; a paste that carries text is left to the
    /// field.) The picture is kept in the project's `assets/images`.
    fn paste_image_shortcut(&mut self, ctx: &egui::Context) {
        let pressed = ctx.input(|i| {
            i.modifiers.command
                && !i.modifiers.shift
                && i.key_pressed(Key::V)
                && !i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
        });
        if !pressed {
            return;
        }
        let Some((target, range, Some(_focused))) = self.image_target(ctx) else { return };
        let Some(image) = crate::platform::clipboard_image() else {
            return; // no picture there: nothing to do
        };
        let stored = self.store_image_pixels(image.width as u32, image.height as u32, image.bytes, true);
        match stored.and_then(|object| self.insert_image_object(&target, range, object, true)) {
            Ok(()) => ctx.request_repaint(),
            Err(error) => self.toast(tr("Could not paste the picture"), error, ToastKind::Error),
        }
    }

    /// Picture files dropped on the writing surface are inserted at the caret.
    /// (In Research, dropped files are attached to the note instead.)
    fn insert_dropped_images(&mut self, ctx: &egui::Context) {
        if self.view != View::Write {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| {
                    p.is_file()
                        && p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                            ["png", "jpg", "jpeg", "gif", "webp"].contains(&e.to_ascii_lowercase().as_str())
                        })
                })
                .collect()
        });
        for path in dropped {
            let Some((target, range, _)) = self.image_target(ctx) else { return };
            let result = self
                .store_image_file(&path, true, "", "", DEFAULT_PICTURE_WIDTH)
                .and_then(|object| self.insert_image_object(&target, range, object, true));
            if let Err(error) = result {
                self.toast(tr("Could not insert the picture"), error, ToastKind::Error);
            }
        }
    }

    /// Show the Search page, optionally with a new query, ready to type in.
    pub fn open_search(&mut self, text: Option<String>) {
        if let Some(text) = text {
            self.search_page.query = text;
        }
        self.search_page.focus = true;
        self.search_page.stale();
        self.view = View::Search;
    }

    /// Go to a search result: the document (or note, or item) with the found
    /// text selected where it can be.
    pub fn open_hit(&mut self, hit: &portmanteau_core::FindHit) {
        use portmanteau_core::{FindSource, HitField};
        match &hit.source {
            FindSource::Item(id) => {
                self.selected_item = Some(id.clone());
                self.view = View::Database;
            }
            FindSource::Document(id) if hit.group == portmanteau_core::SearchGroup::Research => {
                self.selected_research = Some(id.clone());
                self.view = View::Research;
                if hit.field == HitField::Body {
                    self.caret_request = Some(CaretRequest { doc_id: id.clone(), paragraph: hit.paragraph, offset: hit.offset, select: hit.end - hit.start, focus: true });
                }
            }
            FindSource::Document(id) => {
                self.open_doc(id.clone());
                self.write_mode = WriteMode::Continuous;
                if hit.field == HitField::Body {
                    self.caret_request = Some(CaretRequest { doc_id: id.clone(), paragraph: hit.paragraph, offset: hit.offset, select: hit.end - hit.start, focus: true });
                }
            }
        }
    }

    /// Open a document at the first place a database item appears in it. A
    /// research note opens in Research (it has no caret target); an appearance
    /// only in a synopsis or notes just opens the document.
    pub fn open_appearance(&mut self, appearance: &portmanteau_core::Appearance) {
        if appearance.in_research {
            self.selected_research = Some(appearance.doc_id.clone());
            self.view = View::Research;
            if let Some((paragraph, offset)) = appearance.place {
                self.caret_request = Some(CaretRequest { doc_id: appearance.doc_id.clone(), paragraph, offset, select: 0, focus: true });
            }
            return;
        }
        self.open_doc(appearance.doc_id.clone());
        self.write_mode = WriteMode::Continuous;
        if let Some((paragraph, offset)) = appearance.place {
            self.caret_request = Some(CaretRequest { doc_id: appearance.doc_id.clone(), paragraph, offset, select: 0, focus: true });
        }
    }

    /// Follow a link the writer Ctrl/Cmd-clicked: another document in the
    /// project (a research note opens in Research), or a web address.
    pub fn open_link(&mut self, link: &str) {
        if let Some(id) = link.strip_prefix(crate::ui::mention::ITEM_LINK) {
            if self.ws.project.items.iter().any(|item| item.id == id) {
                self.selected_item = Some(id.to_string());
                self.view = View::Database;
            } else {
                self.toast(tr("That item no longer exists"), tr("The link points at something that was deleted."), ToastKind::Info);
            }
        } else if let Some(id) = link.strip_prefix(portmanteau_core::rich_text::NOTE_LINK) {
            match self.ws.project.document(id) {
                Some(doc) if self.ws.project.in_research(doc) && !doc.kind.is_folder() => {
                    self.selected_research = Some(id.to_string());
                    self.view = View::Research;
                }
                Some(_) => self.open_doc(id.to_string()),
                None => self.toast(tr("That document no longer exists"), tr("The link points at something that was deleted."), ToastKind::Info),
            }
        } else if let Some(url) = safe_external_url(link) {
            open_url(url);
        } else {
            self.toast(tr("Not opened"), tr("Only web links are opened from here."), ToastKind::Info);
        }
    }

    /// Open a project folder, make it the one on screen and remember it.
    pub fn open_project_path(&mut self, path: &Path) -> bool {
        self.adopt_workspace(Workspace::open(path), path)
    }

    /// Make `ws` the current project: select something to show and clear
    /// per-project state.
    fn install_workspace(&mut self, ws: Workspace) {
        // Unsaved changes in the project being replaced stay in its safety copy,
        // to be offered back at the next start.
        #[cfg(not(target_arch = "wasm32"))]
        if self.ws.dirty && self.screenshot.is_none() && !cfg!(test) {
            let _ = crate::recovery::write(&crate::recovery::folder(), &self.ws);
        }
        self.recovery_written = false;
        self.last_recovery = None;
        self.showing_welcome = false;
        self.ws = ws;
        self.selected = self
            .ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .or_else(|| self.ws.project.documents.iter().find(|d| !d.kind.is_folder()))
            .map(|d| d.id.clone());
        self.selected_research = self.ws.project.research_docs().first().map(|d| d.id.clone());
        self.selected_item = self.ws.project.items.first().map(|c| c.id.clone());
        self.collapsed.clear();
        self.image_failed.clear();
        self.history = crate::history::History::default();
        self.view = View::Write;
    }

    /// Make an opened project the current one and say what happened.
    fn adopt_workspace(&mut self, opened: Result<Workspace, String>, path: &Path) -> bool {
        match opened {
            Ok(ws) => {
                self.install_workspace(ws);
                self.toast(tr("Project opened"), path.display().to_string(), ToastKind::Ok);
                true
            }
            Err(e) => {
                self.toast(tr("Could not open project"), e, ToastKind::Error);
                false
            }
        }
    }
}

impl PortmanteauApp {
    /// Cmd/Ctrl+Z undoes, Shift+Cmd+Z (or Ctrl+Y) redoes. The keys are consumed
    /// here, before the editor draws, so egui's own per-widget undo (which
    /// would rewind a rebuilt text buffer and lose marks) never sees them.
    fn undo_redo_shortcuts(&mut self, ctx: &egui::Context) {
        if self.history_target().is_none() {
            return;
        }
        // Cmd+Z belongs to egui's own undo while a plain field (a title, a
        // path) has the focus; it is ours only when a rich-text field, or
        // nothing, is focused. Rich fields rebuild their buffer every frame, so
        // egui's per-widget undo would rewind it and lose the formatting.
        if let Some(focused) = ctx.memory(|memory| memory.focused()) {
            if !crate::ui::editor::is_rich_field(ctx, focused) {
                return;
            }
        }
        use egui::Modifiers;
        let (redo, undo) = ctx.input_mut(|input| {
            let redo = input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || input.consume_key(Modifiers::COMMAND, Key::Y);
            let undo = !redo && input.consume_key(Modifiers::COMMAND, Key::Z);
            (redo, undo)
        });
        if undo {
            self.step_history(ctx, true);
        } else if redo {
            self.step_history(ctx, false);
        }
    }

    /// What Undo and Redo act on: the research item or database item open in
    /// those workspaces, otherwise the selected document.
    fn history_target(&self) -> Option<HistoryTarget> {
        match self.view {
            View::Research => self.selected_research.clone().map(HistoryTarget::Doc),
            View::Database => self.selected_item.clone().map(HistoryTarget::Item),
            View::Settings | View::Compile | View::Agent | View::Project | View::History | View::Search => None,
            _ => self.selected.clone().map(HistoryTarget::Doc),
        }
    }

    /// Undo (or redo) one step in what is being edited and, for a document's
    /// body, put the caret where the change was.
    pub fn step_history(&mut self, ctx: &egui::Context, undo: bool) {
        let Some(target) = self.history_target() else { return };
        // Close any open burst first, so the very latest typing is undoable.
        self.observe_history(ctx);
        let applied = {
            let history = &mut self.history;
            let project = &mut self.ws.project;
            let mut step = |item: &mut dyn crate::history::Tracked| {
                if undo { history.undo(item) } else { history.redo(item) }
            };
            match &target {
                HistoryTarget::Doc(id) => project.document_mut(id).map(|doc| {
                    let applied = step(doc);
                    if applied.is_some() {
                        doc.touch();
                    }
                    applied
                }),
                HistoryTarget::Item(id) => project
                    .items
                    .iter_mut()
                    .find(|item| &item.id == id)
                    .map(|item| step(item)),
            }
            .flatten()
        };
        let Some(applied) = applied else { return };
        self.ws.dirty = true;
        if let (HistoryTarget::Doc(id), true) = (&target, applied.field == crate::history::Field::BODY) {
            // The editor keeps its caret in egui's text state under these ids.
            for key in ["prose_body", "script_flow"] {
                let edit_id = Id::unique((key, id.as_str()));
                let mut state =
                    egui::text_edit::TextEditState::load(ctx, edit_id).unwrap_or_default();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(applied.caret),
                )));
                state.store(ctx, edit_id);
            }
        }
        ctx.request_repaint();
    }

    pub fn can_undo(&self) -> bool {
        self.history_key().is_some_and(|key| self.history.can_undo(&key))
    }

    pub fn can_redo(&self) -> bool {
        self.history_key().is_some_and(|key| self.history.can_redo(&key))
    }

    fn history_key(&self) -> Option<String> {
        Some(match self.history_target()? {
            HistoryTarget::Doc(id) => format!("doc:{id}"),
            HistoryTarget::Item(id) => format!("item:{id}"),
        })
    }

    /// Show the history what is being edited, on frames where something was
    /// typed or clicked and while a burst of typing waits to close.
    fn track_history(&mut self, ctx: &egui::Context) {
        let input = ctx.input(|i| !i.events.is_empty() || i.pointer.any_released());
        if input || self.history_pending {
            self.observe_history(ctx);
        }
    }

    /// Note typing and reading time, and the words the history counted, in the
    /// project's activity log.
    fn track_activity(&mut self, ctx: &egui::Context) {
        use crate::activity::FrameInput;
        let counts = matches!(self.view, View::Write | View::Research) || self.writing_is_pinned();
        let (focused, typed, navigated) = ctx.input(|i| {
            let typing_keys = i.events.iter().any(|e| match e {
                egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut => true,
                egui::Event::Key { key, pressed: true, .. } => {
                    matches!(key, egui::Key::Backspace | egui::Key::Delete | egui::Key::Enter)
                }
                _ => false,
            });
            let moving_keys = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::ArrowUp
                            | egui::Key::ArrowDown
                            | egui::Key::PageUp
                            | egui::Key::PageDown
                            | egui::Key::Home
                            | egui::Key::End,
                        pressed: true,
                        ..
                    }
                )
            });
            let scrolled = i.smooth_scroll_delta != Vec2::ZERO;
            (i.focused, typing_keys, moving_keys || scrolled || i.pointer.any_pressed())
        });
        let text_focus = ctx.memory(|m| m.focused().is_some());
        let now = Instant::now();
        let doc = self.selected.clone();
        self.activity.tick(
            now,
            doc.as_deref(),
            FrameInput { focused: focused && counts, typed: typed && text_focus && counts, navigated: navigated && counts },
        );
        if let Some(wait) = self.activity.next_check(now) {
            ctx.request_repaint_after(wait);
        }
        if let Some((doc, typing, reading)) = self.activity.take(now, false) {
            self.record_activity(&doc, typing, reading, Default::default());
        }
        for (id, counted) in self.history.take_counted() {
            // A research note is reading material, not manuscript.
            if self.ws.project.document(&id).is_some_and(|d| d.research.is_some()) {
                continue;
            }
            self.record_activity(&id, 0, 0, counted);
        }
    }

    fn record_activity(&mut self, doc: &str, typing: u32, reading: u32, counted: portmanteau_core::ActivityTotals) {
        let hour = chrono::Local::now().format("%Y-%m-%dT%H").to_string();
        self.ws.execute(
            "stats.record",
            serde_json::json!({
                "hour": hour,
                "doc": doc,
                "typing_secs": typing,
                "reading_secs": reading,
                "added": counted.added,
                "edited": counted.edited,
                "deleted": counted.deleted,
            }),
        );
    }

    fn observe_history(&mut self, ctx: &egui::Context) {
        let Some(target) = self.history_target() else { return };
        let project = &self.ws.project;
        let tracked: Option<&dyn crate::history::Tracked> = match &target {
            HistoryTarget::Doc(id) => project.document(id).map(|d| d as &dyn crate::history::Tracked),
            HistoryTarget::Item(id) => project
                .items
                .iter()
                .find(|item| &item.id == id)
                .map(|item| item as &dyn crate::history::Tracked),
        };
        let Some(tracked) = tracked else { return };
        match self.history.observe(tracked, Instant::now()) {
            Some(left) => {
                self.history_pending = true;
                ctx.request_repaint_after(left + Duration::from_millis(30));
            }
            None => self.history_pending = false,
        }
        self.history.retain(|key| {
            let (kind, id) = key.split_once(':').unwrap_or(("", key));
            match kind {
                "doc" => project.document(id).is_some(),
                "item" => project.items.iter().any(|item| item.id == id),
                _ => false,
            }
        });
    }
}

/// What the history is currently watching.
enum HistoryTarget {
    Doc(String),
    Item(String),
}

impl PortmanteauApp {
    fn binder(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("binder")
            .exact_size(272.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .inner_margin(Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| {
                ui::binder::show(self, ui);
            });
    }

    /// Is the writing page showing in a side panel beside another page? Not in
    /// focus mode, and not when the other page is editing the very same
    /// document (two editors for one text would share their widget ids).
    pub(crate) fn writing_is_pinned(&self) -> bool {
        self.pin_writing
            && self.view != View::Write
            && !self.focus_mode
            && !(self.view == View::Research && self.selected == self.selected_research)
    }

    /// The writing page in a resizable panel on the right: the same editor as
    /// the Write page, on the open document. Other pages keep their own
    /// selection (Research has its own note), so the two do not fight.
    fn pinned_writing(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("pinned_writing")
            .default_size(580.0)
            .min_size(480.0)
            .max_size(980.0)
            .resizable(true)
            .frame(Frame::new().fill(BG()).stroke(Stroke::new(1.0, BORDER())))
            .show(ui, |ui| {
                ui::editor::show(self, ui);
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("inspector")
            .exact_size(304.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(PANEL())
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ui, |ui| {
                ui::inspector::show(self, ui);
            });
    }

    /// A slim edge handle so a hidden panel can be brought back without
    /// reaching for the menu. Focus mode hides the handles too.
    fn binder_stub(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("binder_stub")
            .exact_size(18.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(BG())
                    .inner_margin(Margin::symmetric(1, 6)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    let show = egui::Button::new(
                        RichText::new("›").font(ui_body()).color(MUTED()),
                    )
                    .frame(false)
                    .min_size(Vec2::new(16.0, 28.0));
                    if ui
                        .add(show)
                        .on_hover_text(tr("Show the binder"))
                        .clicked()
                    {
                        self.set_binder_visible(true);
                    }
                });
            });
    }

    fn inspector_stub(&mut self, ui: &mut egui::Ui) {
        egui::Panel::right("inspector_stub")
            .exact_size(18.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(BG())
                    .inner_margin(Margin::symmetric(1, 6)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    let show = egui::Button::new(
                        RichText::new("‹").font(ui_body()).color(MUTED()),
                    )
                    .frame(false)
                    .min_size(Vec2::new(16.0, 28.0));
                    if ui
                        .add(show)
                        .on_hover_text(tr("Show the inspector"))
                        .clicked()
                    {
                        self.set_inspector_visible(true);
                    }
                });
            });
    }

    pub fn set_binder_visible(&mut self, visible: bool) {
        self.settings.show_binder = visible;
        let _ = crate::settings::save_settings(&self.settings);
    }

    pub fn set_inspector_visible(&mut self, visible: bool) {
        self.settings.show_inspector = visible;
        let _ = crate::settings::save_settings(&self.settings);
    }
}

/// Capability probes that drive the *whole* shell, not just `editor::show`.
///
/// The editor probes in `src/ui/editor.rs` render the writing surface alone, so
/// they cannot see a regression caused by the real chrome: the top bar, rail,
/// status bar, binder and inspector panels, toasts, focus order between panels
/// or the narrower editor column. These probes reproduce the body of
/// [`eframe::App::ui`] inside an `egui_kittest` harness so the script
/// autocomplete and arrow-key focus can be checked against the shell a writer
/// actually uses.
///
/// Diagnostics only: they do not replace the behaviour tests next to the code
/// they exercise.
#[cfg(test)]
mod shell_probe {
    use super::*;
    use eframe::egui::accesskit::Role;
    use eframe::egui::{Event, Rect};
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// The real app window: 1440x930.
    const SHELL: Vec2 = Vec2::new(1440.0, 930.0);

    /// The editor column sits between the 62 px rail + 272 px binder on the
    /// left and the 304 px inspector on the right. Anything inside this band is
    /// the writing surface, so the inspector's own text fields are excluded.
    fn in_editor_column(rect: Rect) -> bool {
        let x = rect.center().x;
        (340.0..1130.0).contains(&x)
    }

    /// A demo project open on its first script document, with view = Write and
    /// the first Character cue blanked so the probe types into a known empty
    /// box. Returns the document id and the cue's block index.
    fn shell_fixture() -> (PortmanteauApp, String, usize) {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        app.show_spelling = false;
        app.view = View::Write;
        app.write_mode = WriteMode::Continuous;
        app.focus_mode = false;
        let doc_id = app
            .ws
            .project
            .documents
            .iter()
            .find(|d| d.medium.is_script())
            .map(|d| d.id.clone())
            .expect("the demonstration project has a script document");
        app.selected = Some(doc_id.clone());
        app.selected_block = 0;
        let cue = app
            .ws
            .project
            .document_mut(&doc_id)
            .and_then(|doc| {
                doc.content
                    .paragraphs
                    .iter()
                    .position(|paragraph| paragraph.style_id == "character")
                    .inspect(|&index| {
                        doc.content.paragraphs[index].set_plain_text("");
                    })
            })
            .expect("the script fixture should keep its Character cue");
        (app, doc_id, cue)
    }

    /// The script block's widget id, matching the expression `editor::show`
    /// uses (`Id::unique(("script_block", doc_id, index))`).
    fn block_id(doc_id: &str, index: usize) -> Id {
        let _ = index;
        Id::unique(("script_flow", doc_id))
    }

    fn paragraph_start(document: &portmanteau_core::Document, index: usize) -> usize {
        document
            .content
            .paragraphs
            .iter()
            .take(index)
            .map(|paragraph| paragraph.editor_text().chars().count() + 1)
            .sum()
    }

    /// Draw the shell exactly as `eframe::App::ui` does, without the modal and
    /// screenshot calls (the fixture opens no modal and has no screenshot).
    /// Font installation happens on the first, discarded frame.
    fn shell_harness(app: PortmanteauApp) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>) {
        let app = Rc::new(RefCell::new(app));
        let ui_app = Rc::clone(&app);
        let mut themed = false;
        let mut ready = false;
        let mut harness = Harness::builder()
            .with_size(SHELL)
            .with_max_steps(96)
            .with_accessibility_check(false)
            // Keep the harness lenient about glyphs: the bundled families
            // cover the current symbol set, but a mark outside Liberation and
            // DejaVu would otherwise panic here and hide every shell-level
            // finding behind it (see AGENTS.md, "missing glyphs").
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                    return;
                }
                if !ready {
                    ready = true;
                    return;
                }
                let ctx = ui.ctx().clone();
                crate::ui::editor::shift_return_breaks_line(&ctx);
                let mut app = ui_app.borrow_mut();
                app.top_bar(ui);
                app.status_bar(ui);
                app.rail(ui);
                app.toast_ui(&ctx);
                {
                    let app = &mut *app;
                    let unsaved = app.ws.path.is_none() && app.ws.dirty;
                    app.updater.panel(&ctx, &mut app.settings.updates, unsaved);
                }
                if app.view == View::Write {
                    if !app.focus_mode {
                        app.binder(ui);
                    }
                    if !app.focus_mode {
                        app.inspector(ui);
                    }
                    egui::CentralPanel::default()
                        .frame(Frame::new().fill(BG()))
                        .show(ui, |ui| {
                            crate::ui::editor::show(&mut app, ui);
                        });
                }
            });
        harness.run_steps(6);
        (harness, app)
    }

    #[test]
    fn appearance_tab_offers_theme_actions_colour_rows_and_a_preview() {
        let app = Rc::new(RefCell::new(PortmanteauApp::new(None)));
        let ui_app = Rc::clone(&app);
        let mut harness = Harness::builder()
            .with_size(SHELL)
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                crate::ui::views::appearance::show(&mut ui_app.borrow_mut(), ui);
            });
        harness.run_steps(4);
        for label in ["Duplicate", "Import…", "Export…", "Delete", "PREVIEW", "Window"] {
            assert!(harness.query_by_label(label).is_some(), "missing {label:?}");
        }
        // Built-in themes are listed; the dropdown shows the active one.
        assert!(app.borrow().themes.iter().any(|t| t.id == app.borrow().settings.theme));
    }

    #[test]
    fn editing_a_custom_theme_shows_the_global_hsl_sliders() {
        let mut app = PortmanteauApp::new(None);
        app.themes.push(crate::theme::Theme {
            id: "mine".into(),
            name: "Mine".into(),
            palette: crate::theme::Palette::LIGHT,
            builtin: false,
        });
        app.settings.theme = "mine".into();
        let app = Rc::new(RefCell::new(app));
        let ui_app = Rc::clone(&app);
        let mut harness = Harness::builder()
            .with_size(SHELL)
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                crate::ui::views::appearance::show(&mut ui_app.borrow_mut(), ui);
            });
        harness.run_steps(4);
        for label in ["GLOBAL", "Hue", "Saturation", "Lightness", "Reset sliders"] {
            assert!(harness.query_by_label(label).is_some(), "missing {label:?}");
        }
        // Looking at the sliders changes nothing.
        assert_eq!(app.borrow().themes.last().unwrap().palette, crate::theme::Palette::LIGHT);
    }

    #[test]
    fn shell_character_popup_fills_the_block_from_a_pointer_click() {
        let (app, doc_id, cue) = shell_fixture();
        let (mut harness, app) = shell_harness(app);

        harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| in_editor_column(node.rect()) && node.value().is_some())
            .expect("the script flow should be a multiline input in the editor column")
            .click();
        harness.run_steps(2);

        let id = block_id(&doc_id, cue);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "a real pointer click in the full shell should focus the script block"
        );
        let caret = paragraph_start(
            app.borrow().ws.project.document(&doc_id).unwrap(),
            cue,
        );
        let mut state =
            egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(caret),
        )));
        state.store(&harness.ctx, id);
        harness.run_steps(1);

        harness.input_mut().events.push(Event::Text("ma".into()));
        harness.run_steps(2);
        let body_after_type = app
            .borrow()
            .ws
            .project
            .document(&doc_id)
            .unwrap()
            .content
            .editor_text();
        let selected_after_type = app.borrow().selected_block;
        assert!(
            harness
                .query_by_role_and_label(Role::Button, "Mara Venn")
                .is_some(),
            "typing into the clicked cue should open the completion popup in the full shell; \
             selected={selected_after_type}, body={body_after_type:?}"
        );

        harness
            .get_by_role_and_label(Role::Button, "Mara Venn")
            .click();
        harness.run_steps(2);
        let doc = app.borrow();
        let document = doc.ws.project.document(&doc_id).unwrap();
        let sheet = doc
            .ws
            .project
            .style_sheets
            .iter()
            .find(|sheet| sheet.id == document.style_sheet_id)
            .unwrap();
        let text = document.content.to_script_blocks(sheet)[cue].text.clone();
        assert_eq!(
            text, "Mara Venn",
            "clicking a name in the full shell should fill the Character block"
        );
        assert!(
            app.borrow().new_character.is_none(),
            "choosing a name must not open the new-character modal"
        );
    }

    #[test]
    fn shell_arrows_stay_inside_the_clicked_block() {
        let (mut app, doc_id, _cue) = shell_fixture();
        app.ws
            .project
            .document_mut(&doc_id)
            .unwrap()
            .set_script_blocks(vec![
                portmanteau_core::Block::new(ElementKind::Action, "one\ntwo"),
                portmanteau_core::Block::new(ElementKind::Dialogue, "three"),
            ]);
        let (mut harness, app) = shell_harness(app);

        harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| in_editor_column(node.rect()) && node.value().as_deref().is_some())
            .expect("the script should expose a multiline block in the editor column")
            .click();
        harness.run_steps(2);

        let id = block_id(&doc_id, 0);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "the click should focus the script flow in the full shell"
        );
        let mut state =
            egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(0),
        )));
        state.store(&harness.ctx, id);
        harness.run_steps(1);

        harness.key_press(Key::ArrowDown);
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowDown in the full shell must not move focus out of the flow"
        );
        let down = egui::text_edit::TextEditState::load(&harness.ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| range.primary.index.0)
            .expect("the flow editor should expose its caret");
        assert_eq!(down, 4, "ArrowDown should enter the second visual line");

        harness.key_press(Key::ArrowUp);
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowUp in the full shell must not move focus out of the flow"
        );
        let up = egui::text_edit::TextEditState::load(&harness.ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| range.primary.index.0)
            .expect("the flow editor should expose its caret");
        assert_eq!(up, 0, "ArrowUp should return to the first visual line");
        assert!(app.borrow().selected_block < 2);
    }

    /// The shell-level version of the first-focus-frame bug: the app asks for
    /// paragraph 0's focus (as `+ Add element`, a click into a cue or a menu action
    /// does) in the same frame an unmodified arrow arrives. egui reads the
    /// focused widget's event filter at the start of the pass, so the freshly
    /// requested focus has none yet; without the editor's cancellation the
    /// arrow would hand focus to the next widget in the shell's focus order.
    #[test]
    fn shell_arrow_in_the_first_focus_frame_stays_in_the_block() {
        let (app, doc_id, _cue) = shell_fixture();
        let (mut harness, app) = shell_harness(app);
        let id = block_id(&doc_id, 0);
        assert!(
            !harness.ctx.memory(|memory| memory.has_focus(id)),
            "the fixture should start with no block focused"
        );

        app.borrow_mut().block_focus = Some(0);
        harness.key_press(Key::ArrowDown);
        harness.run_steps(1);

        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "an arrow in the frame that first focuses the flow must stay in it \
             even with the full shell's focus order"
        );
        assert!(
            app.borrow().selected_block < app.borrow().current_doc().unwrap().content.paragraphs.len(),
            "the caret should remain on a paragraph in the flow"
        );
    }

    #[test]
    fn inserting_an_image_copies_asset_and_preserves_rich_document_on_save() {
        let source_dir = std::env::temp_dir().join(portmanteau_core::new_id("image-source"));
        let project_dir = std::env::temp_dir().join(portmanteau_core::new_id("image-project"));
        std::fs::create_dir_all(&source_dir).expect("create source dir");
        let source = source_dir.join("harbor.png");
        image::RgbaImage::new(4, 3)
            .save(&source)
            .expect("write a tiny test image");

        let mut app = PortmanteauApp::new(None);
        let doc_id = app.ws.project.add_document(
            None,
            "Image test",
            DocKind::Chapter,
            portmanteau_core::Medium::Prose,
        );
        app.ws
            .project
            .document_mut(&doc_id)
            .unwrap()
            .set_plain_text("before after");
        app.ws.path = Some(project_dir.clone());
        app.insert_image_from_state(&ImageInsertState {
            target: RichTextTarget::DocumentBody(doc_id.clone()),
            range: 7..7,
            path: source.display().to_string(),
            alt_text: "Harbor map".into(),
            caption: "Low tide".into(),
            standalone: true,
            width: DEFAULT_PICTURE_WIDTH,
            error: String::new(),
        })
        .expect("insert image");

        let document = app.ws.project.document(&doc_id).unwrap();
        let image = document
            .content
            .paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.content.iter())
            .find_map(|item| match item {
                portmanteau_core::InlineContent::Image(image) => Some(image),
                _ => None,
            })
            .expect("rich content references the image object");
        let asset_id = image.asset_id.clone();
        assert_eq!(image.alt_text, "Harbor map");
        assert_eq!(image.caption, "Low tide");
        assert!(project_dir.join("assets").join(&asset_id).is_file());

        portmanteau_api::storage::save_folder(&app.ws.project, &project_dir)
            .expect("save image project");
        let reopened = portmanteau_api::storage::load_folder(&project_dir)
            .expect("reopen image project");
        let reopened_doc = reopened.document(&doc_id).unwrap();
        assert!(reopened_doc.content.paragraphs.iter().any(|paragraph| {
            paragraph.content.iter().any(
                |item| matches!(item, portmanteau_core::InlineContent::Image(image) if image.asset_id == asset_id),
            )
        }));
        assert!(project_dir.join("assets").join(asset_id).is_file());

        let _ = std::fs::remove_dir_all(&source_dir);
        let _ = std::fs::remove_dir_all(&project_dir);
    }

    /// The chrome used to carry controls that did nothing or repeated another:
    /// a rail logo, an "AM" avatar, a top-bar Compile button and snapshot
    /// controls in two inspector tabs. They are gone, and this keeps them gone.
    #[test]
    fn the_shell_has_no_dead_or_repeated_controls() {
        let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
        assert!(
            harness.query_by_label("Compile  ▸").is_none(),
            "navigation to Compile is the rail and the View menu, not a top-bar button"
        );
        assert!(harness.query_by_label("AM").is_none(), "no placeholder avatar");
        assert!(
            harness.query_by_label("Session target").is_none(),
            "the daily target is shown once, in the top bar"
        );
        assert!(
            harness.query_by_label("Take snapshot").is_none(),
            "snapshots are made on the Versions tab, not the Document tab"
        );

        app.borrow_mut().inspector_tab = InspectorTab::History;
        harness.run_steps(3);
        assert!(
            harness.query_by_label("Take snapshot").is_some(),
            "the Versions tab is where a snapshot is taken"
        );
    }

    #[test]
    fn startup_opens_the_last_project_else_the_welcome_project() {
        // First launch: nothing remembered.
        assert_eq!(startup_workspace(None, false, &crate::i18n::Language::english()).0.project.title, "Welcome to Portmanteau");
        // Screenshots and tests stay on the repeatable demonstration project.
        assert_eq!(startup_workspace(None, true, &crate::i18n::Language::english()).0.project.title, "The Salt Road");
        // The remembered project is gone: say so and fall back to the welcome project.
        let missing = std::env::temp_dir().join(portmanteau_core::new_id("no-such-project"));
        let (ws, error) = startup_workspace(Some(&missing.display().to_string()), false, &crate::i18n::Language::english());
        assert!(error.is_some(), "the reason is handed back to be shown");
        assert_eq!(ws.project.title, "Welcome to Portmanteau");
        assert!(ws.last_message.contains("Could not reopen"), "{}", ws.last_message);
        // A project that is there is reopened, not replaced.
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("startup-project"));
        let mut saved = Workspace::new_project("My Novel", ProjectKind::Novel);
        saved.save(Some(dir.clone())).expect("save");
        assert_eq!(startup_workspace(Some(&dir.display().to_string()), false, &crate::i18n::Language::english()).0.project.title, "My Novel");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn update_icon_shows_only_for_a_newer_unskipped_version_and_opens_the_panel() {
        let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
        assert!(harness.query_by_label("Update available").is_none(), "nothing announced at first");

        app.borrow_mut().updater.state = crate::update::UpdateState::Available(portmanteau_update_release("0.9.0"));
        harness.run_steps(3);
        harness.get_by_label("Update available").click();
        harness.run_steps(3);
        assert!(app.borrow().updater.panel_open);

        // Skipping hides the icon.
        {
            let mut app = app.borrow_mut();
            app.settings.updates.skipped_version = Some("0.9.0".into());
            app.updater.panel_open = false;
        }
        harness.run_steps(3);
        assert!(harness.query_by_label("Update available").is_none());
    }

    #[test]
    fn help_menu_check_for_updates_opens_the_panel() {
        let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
        harness.get_by_label("Help").click();
        harness.run_steps(3);
        harness.get_by_label("Check for Updates…").click();
        harness.run_steps(3);
        assert!(app.borrow().updater.panel_open);
        assert_eq!(app.borrow().updater.state, crate::update::UpdateState::Checking);
    }

    /// A release carrying everything an install needs for this system.
    fn installable_release(version: &str) -> portmanteau_update::Release {
        let mut release = portmanteau_update_release(version);
        let base = portmanteau_update::install::DOWNLOAD_PREFIX;
        for name in [portmanteau_update::install::platform_archive_name().unwrap_or("none.zip"), "SHA256SUMS", "SHA256SUMS.minisig"] {
            release.assets.push(portmanteau_update::Asset { name: name.into(), url: format!("{base}v{version}/{name}"), size: 1 });
        }
        release
    }

    #[test]
    fn the_panel_offers_install_only_for_a_signed_build_and_blocks_unsaved_work() {
        if portmanteau_update::install::platform_archive_name().is_none() {
            return; // no packaged build for this kind of computer
        }
        // A release without the signed files can only be downloaded by hand.
        let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
        {
            let mut app = app.borrow_mut();
            app.updater.state = crate::update::UpdateState::Available(portmanteau_update_release("0.9.0"));
            app.updater.panel_open = true;
        }
        harness.run_steps(3);
        assert!(harness.query_by_label("Download").is_some());
        assert!(harness.query_by_label("Install and restart").is_none());

        // A signed release offers the install; unsaved work blocks it.
        app.borrow_mut().updater.state = crate::update::UpdateState::Available(installable_release("0.9.0"));
        {
            let mut app = app.borrow_mut();
            app.ws.dirty = true; // in-memory project with changes
        }
        harness.run_steps(3);
        assert!(harness.query_by_label("Download").is_none());
        harness.get_by_label("Install and restart").click();
        harness.run_steps(3);
        assert_eq!(app.borrow().updater.install, crate::update::InstallState::Idle, "blocked while unsaved");
        assert!(harness.query_by_label("Save your project first (File › Save project as…), then install.").is_some());

        // Saved (or nothing changed): the install starts.
        app.borrow_mut().ws.dirty = false;
        harness.run_steps(3);
        harness.get_by_label("Install and restart").click();
        harness.run_steps(3);
        assert_eq!(app.borrow().updater.install, crate::update::InstallState::Running);
    }

    fn portmanteau_update_release(version: &str) -> portmanteau_update::Release {
        portmanteau_update::Release {
            version: portmanteau_update::parse_version(version).unwrap(),
            tag: format!("v{version}"),
            page_url: "https://github.com/davidroberthoare/portmanteau/releases".into(),
            notes: "- Something new".into(),
            assets: Vec::new(),
        }
    }

    /// Help is the last menu, and About opens from it.
    #[test]
    fn help_menu_opens_about_with_the_real_version() {
        let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
        harness.get_by_label("File").click();
        harness.run_steps(3);
        assert!(harness.query_by_label("Export project as zip…").is_some());
        assert!(harness.query_by_label("Open project zip…").is_some());
        harness.get_by_label("File").click();
        harness.run_steps(3);
        harness.get_by_label("Help").click();
        harness.run_steps(3);
        assert!(harness.query_by_label("Releases and source code").is_none());
        harness.get_by_label("About Portmanteau").click();
        harness.run_steps(3);
        assert!(app.borrow().show_about);
    }

    /// A harness that draws the app through `draw`, exactly as a frame of the
    /// running program does (keys, history tracking and all).
    fn app_harness(app: PortmanteauApp) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>) {
        let app = Rc::new(RefCell::new(app));
        let ui_app = Rc::clone(&app);
        let mut themed = false;
        let mut harness = Harness::builder()
            .with_size(SHELL)
            .with_max_steps(96)
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                    return;
                }
                ui_app.borrow_mut().draw(ui);
            });
        harness.run_steps(6);
        (harness, app)
    }

    fn press(harness: &mut Harness<'static>, modifiers: egui::Modifiers, key: Key) {
        harness.input_mut().events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        harness.run_steps(3);
    }

    fn body_of(app: &Rc<RefCell<PortmanteauApp>>, doc_id: &str) -> String {
        app.borrow()
            .ws
            .project
            .document(doc_id)
            .unwrap()
            .content
            .editor_text()
    }

    /// "Pin writing" keeps the editor beside another page: the open document's
    /// text is on screen next to the Corkboard, and the button takes it away again.
    #[test]
    fn pinned_writing_shows_the_editor_beside_another_page() {
        use egui_kittest::kittest::Queryable;
        let mut app = PortmanteauApp::new(None);
        app.view = View::Corkboard;
        let doc_id = app.selected.clone().expect("the demo opens on a chapter");
        let (mut harness, app) = app_harness(app);
        let editor_inputs = |harness: &Harness<'static>| {
            harness
                .get_all_by_role(egui::accesskit::Role::MultilineTextInput)
                .filter(|node| node.value().is_some_and(|v| !v.is_empty()))
                .count()
        };
        let before = editor_inputs(&harness);
        assert!(!app.borrow().writing_is_pinned());
        harness.get_by_label("Pin writing").click();
        harness.run_steps(4);
        assert!(app.borrow().writing_is_pinned());
        assert!(harness.query_by_label("Unpin writing").is_some());
        assert!(editor_inputs(&harness) > before, "the document's text is shown beside the corkboard");
        // The page beside it keeps working: the open document did not change.
        assert_eq!(app.borrow().selected.as_deref(), Some(doc_id.as_str()));
        harness.get_by_label("Unpin writing").click();
        harness.run_steps(4);
        assert!(!app.borrow().writing_is_pinned());
        assert_eq!(editor_inputs(&harness), before);

        // Never two editors for one text: Research on the very note being written in.
        let mut a = app.borrow_mut();
        a.pin_writing = true;
        a.view = View::Research;
        a.selected_research = a.selected.clone();
        assert!(!a.writing_is_pinned());
    }

    /// Ctrl+F opens the find bar over the open document; typing finds matches,
    /// Enter steps through them and Replace all goes through the command layer.
    #[test]
    fn ctrl_f_finds_in_the_open_document_and_replace_all_changes_it() {
        let app = PortmanteauApp::new(None);
        let doc_id = app.selected.clone().expect("the demo opens on a chapter");
        let (mut harness, app) = app_harness(app);
        press(&mut harness, egui::Modifiers::COMMAND, Key::F);
        assert!(app.borrow().find_bar.open, "Ctrl+F opens the bar");

        harness.input_mut().events.push(Event::Text("harbour".into()));
        harness.run_steps(4);
        let total = app.borrow().find_bar.matches.len();
        assert!(total >= 2, "the first chapter mentions the harbour more than once");
        assert!(harness.query_by_label_contains(&format!("1 of {total}")).is_some());

        press(&mut harness, egui::Modifiers::NONE, Key::Enter);
        assert_eq!(app.borrow().find_bar.current, 1, "Enter goes to the next match");

        {
            let mut app = app.borrow_mut();
            app.find_bar.show_replace = true;
            app.find_bar.replacement = "port".into();
        }
        harness.run_steps(3);
        let before = body_of(&app, &doc_id);
        harness.get_by_label("Replace all").click();
        harness.run_steps(4);
        let after = body_of(&app, &doc_id);
        assert_ne!(before, after);
        assert!(!after.to_lowercase().contains("harbour"));
        assert!(app.borrow().find_bar.matches.is_empty());

        press(&mut harness, egui::Modifiers::NONE, Key::Escape);
        assert!(!app.borrow().find_bar.open, "Esc closes the bar");
    }

    /// The find bar's "Search whole project" link hands the text and options to
    /// the Search page, which opens and runs it.
    #[test]
    fn the_find_bar_can_pass_its_search_to_the_whole_project_page() {
        let app = PortmanteauApp::new(None);
        let (mut harness, app) = app_harness(app);
        press(&mut harness, egui::Modifiers::COMMAND, Key::F);
        harness.input_mut().events.push(Event::Text("harbour".into()));
        harness.run_steps(4);
        harness.get_by_label("Search whole project").click();
        harness.run_steps(4);
        let app = app.borrow();
        assert_eq!(app.view, View::Search);
        assert_eq!(app.search_page.query, "harbour");
        assert!(!app.find_bar.open, "the bar closes");
    }

    /// Clicking the file named in a notice is how the writer opens it; the
    /// notice also stays while the pointer is on it.
    #[test]
    fn a_notice_that_names_a_file_keeps_the_path_to_open() {
        let mut app = PortmanteauApp::new(None);
        app.toast_with_file("PDF compiled", std::path::PathBuf::from("/tmp/x/book.pdf"), ToastKind::Ok);
        let toast = app.toast.as_ref().unwrap();
        assert_eq!(toast.link.as_deref(), Some(std::path::Path::new("/tmp/x/book.pdf")));
        assert!(toast.detail.contains("book.pdf"));
    }

    /// The whole feature through the real window: typing in the prose editor,
    /// Cmd+Z, then Cmd+Shift+Z. egui's own text undo must not interfere.
    #[test]
    fn cmd_z_undoes_typing_in_the_real_window_and_cmd_shift_z_redoes_it() {
        let app = PortmanteauApp::new(None);
        let doc_id = app.selected.clone().expect("the demo opens on a chapter");
        let (mut harness, app) = app_harness(app);
        let original = body_of(&app, &doc_id);

        harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| in_editor_column(node.rect()) && node.value().is_some())
            .expect("the prose editor")
            .click();
        harness.run_steps(2);
        let edit_id = Id::unique(("prose_body", doc_id.as_str()));
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, edit_id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
        state.store(&harness.ctx, edit_id);
        harness.run_steps(1);

        harness.input_mut().events.push(Event::Text("ZZZ ".into()));
        harness.run_steps(3);
        let typed = body_of(&app, &doc_id);
        assert!(typed.starts_with("ZZZ "), "typing reached the document: {:?}", &typed[..20]);
        assert!(app.borrow().can_undo(), "the typing is undoable");

        press(&mut harness, egui::Modifiers::COMMAND, Key::Z);
        assert_eq!(body_of(&app, &doc_id), original, "Cmd+Z removes the typing");
        assert!(app.borrow().can_redo());

        press(&mut harness, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z);
        assert_eq!(body_of(&app, &doc_id), typed, "Cmd+Shift+Z puts it back");

        // And once more down and up, to be sure nothing was left half-applied.
        press(&mut harness, egui::Modifiers::COMMAND, Key::Z);
        assert_eq!(body_of(&app, &doc_id), original);
        press(&mut harness, egui::Modifiers::COMMAND, Key::Y);
        assert_eq!(body_of(&app, &doc_id), typed, "Ctrl+Y also redoes");
    }

    /// Closing the window with work that has no home asks first; a project
    /// with nothing unsaved closes straight away.
    #[test]
    fn closing_with_unsaved_work_asks_first_and_quit_without_saving_closes() {
        let app = PortmanteauApp::new(None);
        let (mut harness, app) = app_harness(app);
        let close = |harness: &mut Harness<'static>| {
            harness
                .input_mut()
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .events
                .push(egui::ViewportEvent::Close);
            harness.run_steps(2);
        };
        // The sample project, untouched: nothing to ask about.
        assert!(!app.borrow().ws.dirty);
        close(&mut harness);
        assert!(!app.borrow().quit_prompt, "nothing unsaved, so no question");

        app.borrow_mut().ws.dirty = true;
        close(&mut harness);
        assert!(app.borrow().quit_prompt, "unsaved work with no home asks");
        harness.run_steps(2);
        assert!(harness.query_by_label("Save…").is_some());
        assert!(harness.query_by_label("Don't save").is_some());
        harness.get_by_label("Cancel").click();
        harness.run_steps(2);
        assert!(!app.borrow().quit_prompt, "Cancel keeps the writer in the app");

        close(&mut harness);
        harness.run_steps(2);
        harness.get_by_label("Save…").click();
        harness.run_steps(3);
        assert!(app.borrow().quit_after_save && app.borrow().path_dialog.is_some(), "Save… opens Save As, and quits after");
    }

    /// A project that already has a folder asks too, and Save writes the folder.
    #[test]
    fn closing_a_saved_project_with_changes_asks_and_save_writes_it() {
        let mut app = PortmanteauApp::new(None);
        let home = std::env::temp_dir().join(portmanteau_core::new_id("quit-saved"));
        app.ws.save(Some(home.clone())).expect("save");
        let before = std::fs::read_to_string(home.join("project.json")).unwrap();
        let (mut harness, app) = app_harness(app);
        app.borrow_mut().ws.project.title = "Quit test title".into();
        app.borrow_mut().ws.dirty = true;
        harness.run_steps(3);
        assert_eq!(
            std::fs::read_to_string(home.join("project.json")).unwrap(),
            before,
            "nothing writes the folder behind the writer's back"
        );
        harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        harness.run_steps(3);
        assert!(app.borrow().quit_prompt);
        harness.get_by_label("Save").click();
        harness.run_steps(3);
        assert!(!app.borrow().ws.dirty);
        assert!(std::fs::read_to_string(home.join("project.json")).unwrap().contains("Quit test title"));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Changes are never written over a project's folder by themselves: a safety
    /// copy is kept elsewhere, and only Save writes the folder (and removes it).
    #[test]
    fn unsaved_changes_go_to_a_safety_copy_and_only_save_writes_the_folder() {
        let mut app = PortmanteauApp::new(None);
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
        let recovery = std::env::temp_dir().join(portmanteau_core::new_id("rec"));
        let home = std::env::temp_dir().join(portmanteau_core::new_id("rec-home"));

        // Never saved: the copy appears while it has changes.
        app.ws.dirty = true;
        app.keep_recovery_copy(&ctx, &recovery);
        assert!(crate::recovery::find(&recovery).is_some(), "a copy is written while it is unsaved");

        // Saved once; then changed: the folder keeps what was saved.
        app.ws.save(Some(home.clone())).expect("save");
        app.keep_recovery_copy(&ctx, &recovery);
        assert!(crate::recovery::find(&recovery).is_none(), "saving removes the copy");
        let saved = std::fs::read_to_string(home.join("project.json")).unwrap();
        app.ws.project.title = "Edited, not saved".into();
        app.ws.dirty = true;
        app.keep_recovery_copy(&ctx, &recovery);
        assert_eq!(std::fs::read_to_string(home.join("project.json")).unwrap(), saved, "the folder is not touched");
        let found = crate::recovery::find(&recovery).expect("the changes are in the copy");
        assert_eq!(found.workspace.project.title, "Edited, not saved");
        assert_eq!(found.workspace.path.as_deref(), Some(home.as_path()));

        app.ws.save(None).expect("save");
        app.keep_recovery_copy(&ctx, &recovery);
        assert!(crate::recovery::find(&recovery).is_none());
        assert!(std::fs::read_to_string(home.join("project.json")).unwrap().contains("Edited, not saved"));
        let _ = std::fs::remove_dir_all(recovery);
        let _ = std::fs::remove_dir_all(home);
    }

    /// What the writer chose (zoom, view mode, Compile format, open project) is
    /// carried into the config so the next session starts there.
    #[test]
    fn the_session_is_mirrored_into_the_config_and_survives_a_restart() {
        let mut app = PortmanteauApp::new(None);
        app.editor_zoom = 1.3;
        app.corkboard_zoom = 0.8;
        app.write_mode = WriteMode::Paged;
        app.compile_format = ExportKind::Epub;
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("session"));
        app.ws.save(Some(dir.clone())).expect("save");
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
        app.persist_session(&ctx);
        let settings = app.settings.clone();
        assert_eq!(settings.editor_zoom, 1.3);
        assert_eq!(settings.corkboard_zoom, 0.8);
        assert!(settings.paged_view);
        assert_eq!(settings.compile_format, "EPUB");
        assert_eq!(settings.last_project.as_deref(), Some(dir.display().to_string().as_str()));
        // The config is plain JSON: it round-trips, and an older file without
        // the new keys still loads.
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<portmanteau_core::AppSettings>(&json).unwrap(), settings);
        let older: portmanteau_core::AppSettings = serde_json::from_str("{\"spellcheck\":false}").unwrap();
        assert!(older.last_project.is_none() && older.editor_zoom == 1.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recent_projects_keep_the_newest_first_without_repeats_and_cap_at_eight() {
        let mut settings = portmanteau_core::AppSettings::default();
        for n in 0..10 {
            settings.remember_project(&format!("/p/{n}"));
        }
        settings.remember_project("/p/4");
        assert_eq!(settings.recent_projects.len(), 8);
        assert_eq!(settings.recent_projects[0], "/p/4");
        assert_eq!(settings.recent_projects.iter().filter(|p| *p == "/p/4").count(), 1);
        assert_eq!(settings.last_project.as_deref(), Some("/p/4"));
    }

    /// A saved project is saved again once the writer pauses; a project that
    /// has never been saved is left alone.
    #[test]
    fn undo_redo_cover_research_and_database_text() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
        let mut app = PortmanteauApp::new(None);

        app.view = View::Research;
        let id = app.selected_research.clone().expect("the demo has research");
        let original = app.ws.project.document(&id).unwrap().content.clone();
        app.observe_history(&ctx);
        app.ws.project.document_mut(&id).unwrap().content =
            portmanteau_core::RichDocument::from_plain_text("Rewritten research note.", "body");
        app.observe_history(&ctx);
        assert!(app.can_undo());
        app.step_history(&ctx, true);
        assert_eq!(app.ws.project.document(&id).unwrap().content, original);
        assert!(app.can_redo());
        app.step_history(&ctx, false);
        assert_eq!(
            app.ws.project.document(&id).unwrap().content.plain_text(),
            "Rewritten research note."
        );

        app.view = View::Database;
        let item = app.selected_item.clone().expect("the demo has database items");
        let before = app.ws.project.items.iter().find(|i| i.id == item).unwrap().notes.clone();
        app.observe_history(&ctx);
        app.ws.project.items.iter_mut().find(|i| i.id == item).unwrap().notes =
            portmanteau_core::RichDocument::from_plain_text("New notes about the character.", "body");
        app.observe_history(&ctx);
        app.step_history(&ctx, true);
        assert_eq!(app.ws.project.items.iter().find(|i| i.id == item).unwrap().notes, before);
        // The research item's history is separate and untouched.
        app.view = View::Research;
        assert!(app.can_undo() && !app.can_redo(), "research keeps its own, separate history");
    }

    /// Plain fields (a title) keep egui's own undo; rich fields are ours.
    #[test]
    fn only_rich_fields_hand_undo_to_the_app() {
        let ctx = egui::Context::default();
        let rich = Id::unique("a-rich-field");
        let plain = Id::unique("a-plain-field");
        crate::ui::editor::mark_rich(&ctx, rich);
        assert!(crate::ui::editor::is_rich_field(&ctx, rich));
        assert!(!crate::ui::editor::is_rich_field(&ctx, plain));
    }

    /// Following a link: a research note opens in Research, a manuscript
    /// document in Write, and only web addresses ever reach the
    /// system's opener.
    #[test]
    fn links_open_the_right_place_and_only_safe_addresses_leave_the_app() {
        let mut app = PortmanteauApp::new(None);
        let note = app.ws.project.research_docs()[0].id.clone();
        app.open_link(&format!("note:{note}"));
        assert_eq!((app.view, app.selected_research.as_deref()), (View::Research, Some(note.as_str())));
        let chapter = app
            .ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .unwrap()
            .id
            .clone();
        app.open_link(&format!("note:{chapter}"));
        assert_eq!((app.view, app.selected.as_deref()), (View::Write, Some(chapter.as_str())));
        app.open_link("note:no-such-document");
        assert!(app.toast.as_ref().is_some_and(|t| t.message.contains("no longer exists")));

        assert_eq!(safe_external_url("https://example.org/a?b=1"), Some("https://example.org/a?b=1"));
        assert_eq!(safe_external_url("https://user@host.test:8080/p?q=1,2#f"), Some("https://user@host.test:8080/p?q=1,2#f"));
        for hostile in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ssh://host",
            "https://x.test/a b",
            "https://x.test/\nrm -rf",
            "-oProxyCommand=evil",
            "https://",
            "https:///path-without-host",
            "https://-evil.test",
            "https://x.test\\evil",
            "https://x.test/\"q",
            "mailto:a@b.test",
            "MAILTO:a@b.test?subject=Hello",
            "mailto:a@b.test?attach=/etc/passwd",
            "",
        ] {
            assert_eq!(safe_external_url(hostile), None, "{hostile:?}");
        }
    }

    /// A picture from the clipboard (or a dropped file) is stored in the project's
    /// assets and put into the text where the caret is, on its own paragraph.
    #[test]
    fn pasted_pixels_are_stored_in_the_project_and_inserted_at_the_caret() {
        let mut app = PortmanteauApp::new(None);
        let doc_id = app.selected.clone().unwrap();
        let target = RichTextTarget::DocumentBody(doc_id.clone());
        let rgba = vec![200u8; 4 * 6 * 4];

        // An unsaved project has nowhere to keep it: say so, change nothing.
        let before = app.ws.project.document(&doc_id).unwrap().content.clone();
        let err = app.store_image_pixels(6, 4, rgba.clone(), true).unwrap_err();
        assert!(err.contains("Save the project"), "{err}");
        assert_eq!(app.ws.project.document(&doc_id).unwrap().content, before);

        let dir = std::env::temp_dir().join(portmanteau_core::new_id("paste"));
        app.ws.save(Some(dir.clone())).unwrap();
        let caret = 12;
        let object = app.store_image_pixels(6, 4, rgba, true).unwrap();
        assert!(dir.join("assets").join(&object.asset_id).is_file(), "the PNG is in the project");
        assert_eq!(object.width.map(|w| w.round()), Some(324.0), "a pasted figure starts 4.5 inches wide");
        app.insert_image_object(&target, caret..caret, object.clone(), true).unwrap();
        let content = &app.ws.project.document(&doc_id).unwrap().content;
        let images: Vec<_> = content
            .paragraphs
            .iter()
            .flat_map(|p| p.content.iter())
            .filter(|item| matches!(item, portmanteau_core::InlineContent::Image(_)))
            .collect();
        assert_eq!(images.len(), 1);
        assert!(content.paragraphs.iter().any(|p| p.style_id == "image"), "on its own paragraph");
        assert!(app.ws.dirty);
        // The text either side of the caret is untouched.
        assert!(content.plain_text().starts_with(&before.plain_text()[..caret]));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Where a paste lands: the focused note body or document body, never a script.
    #[test]
    fn pictures_target_the_document_or_note_being_written_in_but_not_scripts() {
        let ctx = egui::Context::default();
        let mut app = PortmanteauApp::new(None);
        app.view = View::Research;
        let note = app.selected_research.clone().unwrap();
        let target = app.image_target(&ctx).expect("a research note takes pictures");
        assert!(matches!(&target.0, RichTextTarget::DocumentBody(id) if *id == note));
        app.view = View::Write;
        assert!(app.image_target(&ctx).is_some());
        app.selected = app.ws.project.documents.iter().find(|d| d.medium.is_script()).map(|d| d.id.clone());
        assert!(app.image_target(&ctx).is_none(), "scripts take no pictures");
        app.view = View::Compile;
        assert!(app.image_target(&ctx).is_none());
    }

    /// A demo project open on its first prose chapter in the Write view.
    fn prose_fixture() -> (PortmanteauApp, String) {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        app.show_spelling = false;
        app.view = View::Write;
        app.write_mode = WriteMode::Continuous;
        app.focus_mode = false;
        let doc_id = app
            .ws
            .project
            .documents
            .iter()
            .find(|d| !d.medium.is_script() && d.title.starts_with("Chapter One"))
            .map(|d| d.id.clone())
            .expect("the demonstration project has Chapter One");
        app.selected = Some(doc_id.clone());
        (app, doc_id)
    }

    fn click_the_body(harness: &mut Harness<'static>) {
        harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| in_editor_column(node.rect()) && node.value().is_some())
            .expect("the prose body is a multiline input in the editor column")
            .click();
        harness.run_steps(2);
    }

    /// Shift+Return types a line break inside the paragraph; Return starts a new one.
    #[test]
    fn shift_return_in_the_prose_body_is_a_line_break_and_return_a_new_paragraph() {
        let (app, doc_id) = prose_fixture();
        let (mut harness, app) = shell_harness(app);
        click_the_body(&mut harness);
        let body_id = egui::Id::unique(("prose_body", doc_id.as_str()));
        let at_start = |harness: &Harness<'static>| {
            let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
            state.store(&harness.ctx, body_id);
        };
        let (paragraphs, breaks) = {
            let app = app.borrow();
            let content = &app.ws.project.document(&doc_id).unwrap().content;
            let breaks = content
                .paragraphs
                .iter()
                .flat_map(|p| &p.content)
                .filter(|i| matches!(i, portmanteau_core::InlineContent::HardBreak))
                .count();
            (content.paragraphs.len(), breaks)
        };
        at_start(&harness);
        harness.run_steps(1);
        harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
        harness.run_steps(3);
        {
            let app = app.borrow();
            let content = &app.ws.project.document(&doc_id).unwrap().content;
            let now = content
                .paragraphs
                .iter()
                .flat_map(|p| &p.content)
                .filter(|i| matches!(i, portmanteau_core::InlineContent::HardBreak))
                .count();
            assert_eq!(content.paragraphs.len(), paragraphs, "Shift+Return must not add a paragraph");
            assert_eq!(now, breaks + 1, "Shift+Return adds a line break");
            assert!(matches!(
                content.paragraphs[0].content.first(),
                Some(portmanteau_core::InlineContent::HardBreak)
            ));
        }
        at_start(&harness);
        harness.run_steps(1);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        assert_eq!(
            app.borrow().ws.project.document(&doc_id).unwrap().content.paragraphs.len(),
            paragraphs + 1,
            "plain Return still starts a paragraph"
        );
    }

    /// The prose editor has the paragraph-style dropdown and it restyles the caret's paragraph.
    #[test]
    fn the_prose_editor_has_a_paragraph_style_dropdown() {
        let (app, doc_id) = prose_fixture();
        let (mut harness, app) = shell_harness(app);
        click_the_body(&mut harness);
        let before = app.borrow().ws.project.document(&doc_id).unwrap().content.paragraphs[0].style_id.clone();
        assert_ne!(before, "chapter-heading");
        let body_id = egui::Id::unique(("prose_body", doc_id.as_str()));
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
        state.store(&harness.ctx, body_id);
        harness.run_steps(2);
        harness.get_by_value("Body").click();
        harness.run_steps(3);
        harness.get_by_label("Chapter Heading").click();
        harness.run_steps(3);
        let after = app.borrow().ws.project.document(&doc_id).unwrap().content.paragraphs[0].style_id.clone();
        assert_eq!(after, "chapter-heading");
        assert!(app.borrow().ws.dirty);
    }

    /// A new chapter has no title text to select: the field is empty (it shows a
    /// hint) and takes the keyboard; the binder meanwhile shows "Untitled chapter".
    #[test]
    fn a_new_chapter_starts_with_an_empty_focused_title_and_a_fallback_name() {
        let (mut app, _) = prose_fixture();
        app.new_document(None);
        let id = app.selected.clone().unwrap();
        let doc = app.ws.project.document(&id).unwrap();
        assert_eq!(doc.title, "");
        assert_eq!(crate::ui::display_title(doc), "Untitled chapter");
        assert_eq!(app.title_focus.as_deref(), Some(id.as_str()));
        let (mut harness, app) = shell_harness(app);
        harness.run_steps(3);
        let title_id = egui::Id::unique(("prose_title", id.as_str()));
        assert!(harness.ctx.memory(|m| m.has_focus(title_id)), "the title field has the keyboard");
        assert!(app.borrow().title_focus.is_none());
    }
}
