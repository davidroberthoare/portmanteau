// The only module that knows about Tauri (tauri-migration.md §5.11).
// Types in ./types are generated from Rust (`UPDATE_TS_BINDINGS=1 cargo test
// -p portmanteau-api --features ts --test ts_bindings`); never edit them.
import { transport } from "./transport";
import { useProject } from "../state/project";
import type { DatabaseItem } from "./types/DatabaseItem";
import type { Document } from "./types/Document";
import type { ItemKind } from "./types/ItemKind";
import type { DocumentRow } from "./types/DocumentRow";
import type { ElementStyles } from "./types/ElementStyles";
import type { ElementStyle } from "./types/ElementStyle";
import type { ImageObject } from "./types/ImageObject";
import type { InlineContent } from "./types/InlineContent";
import type { InlineMark } from "./types/InlineMark";
import type { NoteObject } from "./types/NoteObject";
import type { RichDocument } from "./types/RichDocument";
import type { RichParagraph } from "./types/RichParagraph";
import type { StyleSheet } from "./types/StyleSheet";
import type { PageMargins } from "./types/PageMargins";
import type { TextRun } from "./types/TextRun";
import type { ReviewInfo } from "./types/ReviewInfo";
import type { VersionRules } from "./types/VersionRules";
import type { Comment } from "./types/Comment";
import type { Reply as CommentReply } from "./types/Reply";

/** What every command answers; `data` is typed per command by the wrappers below. */
export interface Reply<T> {
  /** The project's revision after this command; an editor remembers the one its own save produced. */
  revision: number;
  ok: boolean;
  command: string;
  message: string;
  data: T;
}

/** The one door to the Rust core. Views never call `invoke` themselves. */
export function execute<T = unknown>(command: string, payload: object = {}): Promise<Reply<T>> {
  return transport().call<Reply<T>>("execute", { command, payload });
}

/** A failed reply becomes an exception, so views handle one path. */
async function ok<T>(pending: Promise<Reply<T>>): Promise<T> {
  const reply = await pending;
  if (!reply.ok) throw new Error(reply.message);
  useProject.getState().sawOwn(reply.revision);
  return reply.data;
}

/** One thing a co-writer changed (`review.changes`). */
export interface ReturnedChange {
  id: string;
  kind: "text" | "field" | "new" | "delete" | "restore" | "move" | "order" | "item" | "item_new" | "item_delete";
  title: string;
  field: string;
  before: string;
  after: string;
  conflict: boolean;
  /** Only formatting differs, so `before` and `after` read the same. */
  formatting: boolean;
}

export interface ReturnedProposal {
  reader: string;
  changes: ReturnedChange[];
  comments: number;
  revision: number;
}

/** A file that came back: where it is, or its bytes as base64. */
export type Returned = { path: string } | { data: string };

/** What `review.import` did. */
export interface ImportedComments {
  warning: string;
  reader: string;
  added: number;
  updated: number;
  skipped: number;
  detached: number;
  missing: { title: string; quote: string; text: string }[];
  documents: string[];
}

/** The fields of `project.info` the shell uses. */
export interface ProjectInfo {
  id: string;
  title: string;
  subtitle: string;
  author: string;
  genre: string;
  logline: string;
  contact: string;
  draft_label: string;
  draft_date: string;
  cover_image: string;
  labels: string[];
  goals: { daily_words: number; weekly_words: number; daily_minutes: number; weekly_minutes: number; show_meter: boolean; encouragement: boolean };
  kind: string;
  words: number;
  today_words: number;
  dirty: boolean;
  path: string | null;
  /** Set when the open project is a copy someone sent. */
  review: ReviewInfo | null;
  /** The names copies have been sent to. */
  readers: string[];
}

/** What the window needs besides the project (the Tauri command `app_info`). */
export interface AppInfo {
  recent: string[];
  save_draft: string;
  welcome: boolean;
  notice: string | null;
  version: string;
  /** Development aids from the environment (PORTMANTEAU_VIEW, _DOC, _THEME). */
  options: { view: string | null; doc: string | null; theme: string | null; lang?: string | null; shots: boolean };
}

export type ProjectKind = "Novel" | "Film" | "Television" | "Theatre" | "Mixed";
export const PROJECT_KINDS: ProjectKind[] = ["Novel", "Film", "Television", "Theatre", "Mixed"];

export interface Checkpoint { id: string; label: string; created: string; kind: string; words: number; auto: boolean }
export interface HistoryInfo { snapshots: number; snapshot_bytes: number; checkpoints: number; checkpoint_bytes: number; limit_mb: number; over: boolean }
export interface SnapshotRow { id: string; document_id: string; document: string; name: string; note: string; created: string; words: number; auto: boolean }
export interface CheckpointDiff {
  id: string;
  label: string;
  created: string;
  words_before: number;
  words_after: number;
  documents: { id: string; title: string; state: "added" | "removed" | "changed"; words_before: number; words_after: number }[];
  lines?: SnapshotDiff["lines"];
  added?: number;
  removed?: number;
}

export interface SnapshotDiff {
  document_id: string; document: string; snapshot_id: string; snapshot: string; created: string;
  words_before: number; words_after: number; added: number; removed: number; changes: number;
  lines: { kind: "same" | "add" | "remove"; text: string; hunk?: number }[];
}
export interface ItemDetail {
  item: DatabaseItem;
  appearances: { doc_id: string; title: string; excerpt: string; by_link: boolean; in_research: boolean; paragraph: number | null; offset: number | null }[];
  linked_from: { id: string; title: string }[];
}
export const ITEM_KINDS: ItemKind[] = ["Character", "Place", "Event", "Prop", "Custom"];
export interface ResearchNote { id: string; title: string; kind: string; source: string; words: number; attachments: string[] }
export const RESEARCH_KINDS = ["Note", "Interview", "Data", "Archive", "Image", "Place"];

/** The writer's preferences (the same `config.json` the egui shell uses); the parts the window needs. */
export interface AppSettings {
  spellcheck: boolean;
  grammar_style: boolean;
  show_neighbours: boolean;
  split_on_heading: boolean;
  ui_font: string;
  language: string;
  show_binder: boolean;
  show_inspector: boolean;
  paged_view: boolean;
  ui_scale: number;
  theme: string;
  interface_language: string;
  language_chosen: boolean;
  updates: { auto_check: boolean; last_checked: number | null; skipped_version: string | null };
}
export type ThemeColors = Record<string, string>;
/** A theme file in the writer's `themes` folder. */
export interface UserTheme { id: string; json: { name?: string; colors?: ThemeColors } }

/** A named (non-project) command of the core. */
const call = <T>(name: string, args?: Record<string, unknown>) => transport().call<T>(name, args);

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  settingsGet: () => call<AppSettings>("settings_get"),
  settingsUpdate: (patch: Partial<AppSettings>) => call<AppSettings>("settings_update", { patch }),
  recoveryInfo: () => call<{ title: string; saved: string; original: string | null } | null>("recovery_info"),
  recoveryKeep: () => call<void>("recovery_keep"),
  recoveryAnswer: (answer: "restore" | "discard" | "later") => call<void>("recovery_answer", { answer }),
  styleDefaultsGet: () => call<ElementStyles>("style_defaults_get"),
  styleDefaultsSave: (styles: ElementStyles | null) => call<void>("style_defaults_save", { styles }),
  themeSave: (id: string | null, name: string, colors: ThemeColors) => call<string>("theme_save", { id, name, colors }),
  themeDelete: (id: string) => call<void>("theme_delete", { id }),
  themeImport: (path: string) => call<string>("theme_import", { path }),
  themeExport: (name: string, colors: ThemeColors, path: string) => call<void>("theme_export", { name, colors, path }),
  languageImport: (path: string) => call<string>("language_import", { path }),
  languageExport: (text: string, path: string) => call<void>("language_export", { text, path }),
  welcomeLocalize: (code: string) => call<void>("welcome_localize", { code }),
  /** Desktop only: leave a copy someone sent and go back to the writer's own project. */
  copyClose: () => call<void>("copy_close"),
  languagesUser: () => call<{ id: string; json: unknown }[]>("languages_user"),
  themesUser: () => call<UserTheme[]>("themes_user"),
  styleUpdate: (args: Record<string, Partial<ElementStyle>>) => ok(execute<unknown>("style.update", args)),
  projectNew: (args: { title: string; kind: ProjectKind; starter_pages?: { front: boolean; title: string; text: string; include: boolean }[]; first_page?: { title: string; paragraphs: { style: string; text: string }[] } }) => ok(execute<ProjectInfo>("project.new", args)),
  projectOpen: (args: { path: string }) => ok(execute<ProjectInfo>("project.open", args)),
  /** Without a path it saves to the project's own folder. */
  projectSave: (args: { path?: string } = {}) => ok(execute<{ message: string }>("project.save", args)),
  projectPack: (args: { path: string }) => ok(execute<{ message: string }>("project.pack", args)),
  reviewReturn: (args: { path: string }) => ok(execute<{ message: string }>("review.return", args)),
  reviewShareData: (args: { reader: string; documents?: string[]; message?: string; can_edit?: boolean; whole?: boolean; own_comments?: boolean; attachments?: boolean }) =>
    ok(execute<{ data: string; review_id: string }>("review.create", { ...args, as_data: true })),
  reviewReturnData: () => ok(execute<{ data: string }>("review.return", { as_data: true })),
  reviewChanges: (args: Returned) => ok(execute<ReturnedProposal>("review.changes", args)),
  reviewApply: async (args: Returned & { accept: string[]; revision: number }) => {
    const reply = await execute<{ reader: string; accepted: number; comments: number; documents: string[] }>("review.apply", args);
    if (!reply.ok) throw new Error(reply.message);
    return reply.data;
  },
  // Not marked as our own change, so the open editor and every list read the project again.
  reviewImport: async (args: Returned) => {
    const reply = await execute<ImportedComments>("review.import", args);
    if (!reply.ok) throw new Error(reply.message);
    return reply.data;
  },
  reviewCreate: (args: { reader: string; documents?: string[]; message?: string; can_edit?: boolean; whole?: boolean; own_comments?: boolean; attachments?: boolean; path: string }) =>
    ok(execute<{ message: string; review_id: string }>("review.create", args)),
  projectOpenData: (args: { data: string; folder: string }) => ok(execute<ProjectInfo>("project.open_zip", args)),
  projectOpenZip: (args: { path: string; folder: string }) => ok(execute<ProjectInfo>("project.open_zip", args)),
  projectInfo: () => ok(execute<ProjectInfo>("project.info")),
  documentList: () => ok(execute<DocumentRow[]>("document.list")),
  documentCreate: (args: { parent?: string; title?: string; kind?: string; medium?: string }) => ok(execute<{ id: string }>("document.create", args)),
  documentSplit: (args: { id: string; paragraph: number; title?: string }) => ok(execute<{ id: string; from: string }>("document.split", args)),
  documentMerge: (args: { id: string }) => ok(execute<{ id: string; paragraph: number }>("document.merge", args)),
  documentDelete: (args: { id: string }) => ok(execute<{ id: string; removed: unknown[] }>("document.delete", args)),
  documentRestore: (args: { documents: unknown[] }) => ok(execute<unknown>("document.restore", args)),
  documentMove: (args: { id: string; direction?: "up" | "down"; parent?: string | null; index?: number; before?: string }) => ok(execute<unknown>("document.move", args)),
  documentGet: (args: { id: string }) => ok(execute<Document>("document.get", args)),
  /** `content` is a whole RichDocument (§5.4); the other fields are as in the command catalogue. */
  documentUpdate: (args: {
    id: string;
    title?: string;
    text?: string;
    content?: RichDocument;
    synopsis?: string | RichDocument;
    notes?: string | RichDocument;
    status?: string;
    label?: string;
    include_in_export?: boolean;
    show_title?: boolean;
    list_in_contents?: boolean;
    word_target?: number;
    medium?: string;
  }) => ok(execute<Document>("document.update", args)),
  documentSnapshot: (args: { id: string; name?: string }) => ok(execute<unknown>("document.snapshot", args)),
  commentList: (args: { id: string }) => ok(execute<CommentRow[]>("comment.list", args)),
  /** `start`/`end` are characters over the whole document (`pmPosToDocChar`). */
  commentAdd: (args: { id: string; start: number; end: number; text: string }) => ok(execute<Comment>("comment.add", args)),
  commentUpdate: (args: { id: string; comment: string; text?: string; resolved?: boolean }) => ok(execute<unknown>("comment.update", args)),
  commentReply: (args: { id: string; comment: string; text: string }) => ok(execute<unknown>("comment.reply", args)),
  commentDelete: (args: { id: string; comment: string }) => ok(execute<unknown>("comment.delete", args)),
  checkpoints: () => ok(execute<Checkpoint[]>("project.checkpoints")),
  checkpointSave: (args: { label?: string }) => ok(execute<{ id: string }>("project.checkpoint", args)),
  checkpointDiff: (args: { id: string; document?: string }) => ok(execute<CheckpointDiff>("checkpoint.diff", args)),
  checkpointRestore: (args: { id: string }) => ok(execute<unknown>("project.restore_checkpoint", args)),
  snapshots: () => ok(execute<SnapshotRow[]>("project.snapshots")),
  snapshotDelete: (args: { document_id: string; id: string }) => ok(execute<unknown>("snapshot.delete", args)),
  checkpointDelete: (args: { id: string }) => ok(execute<unknown>("checkpoint.delete", args)),
  /** Read the rules for automatic versions, or change those given. */
  versionRules: (args: Partial<VersionRules> = {}) => ok(execute<VersionRules>("history.rules", args)),
  historyInfo: () => ok(execute<HistoryInfo>("history.info")),
  historyTidy: (args: { preview?: boolean } = {}) => ok(execute<{ removed: number }>("history.tidy", args)),
  snapshotDiff: (args: { document_id: string; id: string }) => ok(execute<SnapshotDiff>("snapshot.diff", args)),
  snapshotRevert: (args: { document_id: string; id: string; changes: number[] }) => ok(execute<unknown>("snapshot.revert", args)),
  activity: () => ok(execute<ActivityReport>("stats.activity")),
  statsRecord: (args: { hour: string; doc?: string; typing_secs?: number; reading_secs?: number; added?: number; edited?: number; deleted?: number }) => ok(execute<unknown>("stats.record", args)),
  exportFormats: () => ok(execute<ExportFormat[]>("export.formats")),
  exportSettings: (format: string) => ok(execute<CompileSettings>("export.settings.get", { format })),
  exportUpdate: (format: string, patch: Record<string, unknown>) => ok(execute<unknown>("export.settings.update", { format, ...patch })),
  exportReset: (format: string) => ok(execute<unknown>("export.settings.reset", { format })),
  report: (args: { report: ReportName; ids: string[]; headings: Record<string, string>; path?: string }) => ok(execute<ReportData>("report.get", args)),
  exportPreview: (format: string) => ok(execute<CompilePreview>("export.preview", { format })),
  exportEbook: () => ok(execute<EbookPreview>("export.ebook", {})),
  exportRun: (format: string, path?: string) => ok(execute<ExportResult>("export.run", { format, ...(path ? { path } : {}) })),
  exportLayout: (args: { format?: string; document?: string; from?: number; count?: number }) => ok(execute<PageLayout>("export.layout", args)),
  /** The command desk: any command, with the whole reply (success or not) handed back. */
  commandList: () => ok(execute<{ name: string; description: string; example: string }[]>("commands")),
  raw: async (command: string, payload: object): Promise<Reply<unknown>> => {
    const reply = await execute(command, payload);
    if (reply.ok) useProject.getState().sawOwn(reply.revision);
    return reply;
  },
  importPreview: (a: ImportOptions) => ok(execute<ImportPreview>("document.import_preview", { ...a, format: a.format || undefined })),
  importRun: (a: ImportOptions & { documents: { include: boolean; title: string }[]; add_characters: boolean; fill_details: boolean }) =>
    ok(execute<{ documents: { id: string }[]; message: string; warnings: string[] }>("document.import", {
      path: a.path, format: a.format || undefined, split: a.split, style_map: a.style_map, documents: a.documents, add_characters: a.add_characters,
      ...(a.fill_details ? {} : { details: {} }),
    })),
  analysis: (args: { id?: string }) => ok(execute<TextAnalysis>("stats.analysis", args)),
  snapshotRestore: (args: { document_id: string; id: string }) => ok(execute<unknown>("snapshot.restore", args)),
  projectUpdate: (args: { title?: string; subtitle?: string; author?: string; genre?: string; logline?: string; contact?: string; draft_label?: string; draft_date?: string; labels?: string[]; goals?: Partial<Goals> }) =>
    ok(execute<unknown>("project.update", args)),
  /** Copies a PNG/JPEG into the (saved) project; the returned picture is placed by the editor. */
  imageAdd: (args: { path?: string; data?: string; extension?: string; standalone?: boolean; width?: number; alt_text?: string; caption?: string }) =>
    ok(execute<{ image: ImageObject }>("image.add", args)),
  itemList: (args: { kind?: ItemKind } = {}) => ok(execute<{ items: DatabaseItem[] }>("item.list", args)),
  itemAdd: (args: { kind?: ItemKind; title: string; notes?: string; tags?: string[] }) => ok(execute<{ id: string }>("item.add", args)),
  spellCheck: (args: { id?: string; text?: string; paragraphs?: number[]; language?: string }) =>
    ok(execute<{ count: number; issues: { paragraph: number; start: number; end: number; word: string }[] }>("spell.check", args)),
  itemGet: (args: { id: string }) => ok(execute<ItemDetail>("item.get", args)),
  itemUpdate: (args: { id: string; kind?: ItemKind; title?: string; notes?: RichDocument; tags?: string[]; color?: number }) => ok(execute<unknown>("item.update", args)),
  itemDelete: (args: { id: string }) => ok(execute<unknown>("item.delete", args)),
  itemFromCues: (args: { preview?: boolean } = {}) => ok(execute<{ added?: string[]; characters?: { name: string; speeches: number }[] }>("item.from_cues", args)),
  researchList: () => ok(execute<ResearchNote[]>("research.list")),
  researchAdd: (args: { title?: string; kind?: string; source?: string; body?: string }) => ok(execute<{ id: string }>("research.add", args)),
  researchUpdate: (args: { id: string; title?: string; kind?: string; source?: string }) => ok(execute<unknown>("research.update", args)),
  researchAttach: (args: { id: string; path: string }) => ok(execute<{ name: string }>("research.attach", args)),
  researchDetach: (args: { id: string; name: string }) => ok(execute<unknown>("research.detach", args)),
  researchDelete: (args: { id: string }) => ok(execute<unknown>("research.delete", args)),
  searchFind: (args: { query: string; case_sensitive?: boolean; whole_word?: boolean; regex?: boolean; groups?: string[]; fields?: string[]; limit?: number }) =>
    ok(execute<{ total: number; hits: { kind: string; id: string; title: string; group: string; field: string; start: number; end: number; paragraph: number; offset: number; excerpt: string }[] }>("search.find", args)),
  setCover: (args: { path: string; format?: string }) => ok(execute<unknown>("project.set_cover", args)),
  searchReplace: (args: { query: string; replacement: string; case_sensitive?: boolean; whole_word?: boolean; regex?: boolean; groups?: string[]; fields?: string[]; id?: string; field?: string; start?: number }) =>
    execute<unknown>("search.replace", args).then((r) => { if (!r.ok) throw new Error(r.message); useProject.getState().sawOwn(r.revision); return { message: r.message }; }),
  spellSuggest: (args: { word: string; limit?: number }) => ok(execute<{ suggestions: string[] }>("spell.suggest", args)),
  spellAdd: (args: { word: string }) => ok(execute<{ word: string }>("spell.add", args)),
  spellIgnore: (args: { word: string }) => ok(execute<{ word: string }>("spell.ignore", args)),
  spellLanguage: (args: { language?: string } = {}) =>
    ok(execute<{ language: string; languages: { code: string; label: string }[] }>("spell.language", args)),
  grammarCheck: (args: { id: string; paragraphs?: number[]; style?: boolean; language?: string }) =>
    ok(execute<{ count: number; issues: { paragraph: number; start: number; end: number; text: string; kind: string; message: string; fixes: string[] }[] }>("grammar.check", args)),
  stats: () => ok(execute<{ words: number; pages: number }>("stats")),
  /** The document's style sheet and the CSS the editor wears (see `style.css`). */
  styleCss: (args: { id: string }) => ok(execute<{ css: string; sheet: StyleSheet }>("style.css", args)),
  styleGet: () => ok(execute<ElementStyles>("style.get")),
  styleSheets: () => ok(execute<StyleSheet[]>("style.sheets")),
  styleSheet: (args: { sheet: string; margins: Partial<PageMargins> }) => ok(execute<StyleSheet>("style.sheet", args)),
  styleAdd: (args: { sheet: string; name: string }) => ok(execute<{ id: string }>("style.add", args)),
  styleEdit: (args: { sheet: string; id: string; name?: string; format?: Partial<ElementStyle>; next_style?: string | null }) => ok(execute<StyleSheet>("style.edit", args)),
  styleRemove: (args: { sheet: string; id: string }) => ok(execute<{ id: string }>("style.remove", args)),
};

export { onProjectChanged } from "./events";
export type { ProjectChanged } from "./transport";
export { useTransport } from "./transport";
export const assetUrl = (path: string): string => transport().assetUrl(path);
export type { DatabaseItem, ItemKind, Document, DocumentRow, ElementStyles, ImageObject, InlineContent, InlineMark, NoteObject, RichDocument, RichParagraph, StyleSheet, TextRun, Comment, CommentReply };

/** One row of `comment.list`: the record, where it is now (null when its passage is gone) and that text. */
export type CommentRow = Comment & { start: number | null; end: number | null; attached: boolean; passage: string | null; can_resolve: boolean; can_change: boolean };

export interface Totals { typing_secs: number; reading_secs: number; added: number; edited: number; deleted: number }
export interface Goals { daily_words: number; weekly_words: number; daily_minutes: number; weekly_minutes: number; show_meter: boolean; encouragement: boolean }
export interface Progress {
  today: Totals; week: Totals;
  daily_words: number | null; weekly_words: number | null; daily_minutes: number | null; weekly_minutes: number | null;
  streak: number; longest_streak: number;
}
export interface ActivityReport {
  goals: Goals;
  progress: Progress;
  totals: { today: Totals; week: Totals; last_30_days: Totals; all_time: Totals };
  days: { date: string; totals: Totals }[];
  weeks: { week: string; totals: Totals }[];
  hours_of_day: Totals[];
  documents: { id: string; title: string; words: number; totals: Totals }[];
  badges: { id: string; name: string; description: string; earned: boolean }[];
  encouragement: string;
}
export interface TextAnalysis {
  words: number; sentences: number; paragraphs: number; unique_words: number; variety: number;
  avg_sentence_words: number; longest_sentence_words: number; long_sentences: number; sentence_lengths: number[];
  avg_paragraph_words: number; dialogue_share: number; ly_words: number; reading_ease: number; grade_level: number; reading_minutes: number;
  top_words: [string, number][]; echoes: [string, number][];
}

export interface ExportFormat { id: string; extension: string; description: string }
/** The parts of `ExportSettings` the Compile page edits. */
export interface PageFurniture { odd: PageSlots; even: PageSlots; first: PageSlots }
export interface PageSlots { header: [string, string, string]; footer: [string, string, string] }
export interface HeaderFooter {
  page_numbers: boolean;
  number_format: string;
  start_number: number;
  restart_body_numbering: boolean;
  different_odd_even: boolean;
  different_first_page: boolean;
  no_header_on_chapter_openers: boolean;
  body: PageFurniture;
}
export interface CompileSettings {
  kind: string;
  margins: PageMargins | null;
  header_footer: HeaderFooter;
  paper: string;
  font: string;
  font_size: number;
  line_spacing: number;
  include_title_page: boolean;
  include_toc: boolean;
  toc_title: string;
  toc_entries: string;
  toc_after: string | null;
  include_cover: boolean;
  /** This format's own cover picture; blank uses the project cover. */
  cover_image: string;
  styles: ElementStyles;
  toc_page_numbers: boolean;
  notes_at: string;
  include_chapter_numbers: boolean;
  include_scene_numbers: boolean;
  include_synopsis: boolean;
  include_comments: boolean;
  include_notes: boolean;
  include_hyperlinks: boolean;
  mirror_margins: boolean;
  chapters_start_right: boolean;
  output_path: string;
  compile_type: string | null;
  /** "Everything", "Contents", "Scripts", "Prose", "FrontMatter", "BackMatter", "Research" or one binder item. */
  scope: string | { Subtree: string };
  each_separately: boolean;
}
export type ReportName = "outline" | "corkboard" | "database";
export interface ReportData { columns: string[]; rows: string[][]; csv: string; filename: string; path: string | null }

export interface CompilePreview {
  compile_type: string;
  kinds: string[];
  sections: { id: string; title: string; medium: string; words: number; pages: number | null }[];
  skipped: { id: string; title: string; reason: string }[];
  files: number;
  words: number;
  pages: number;
}
export interface ExportResult { path: string; bytes: number; words: number; format: string; message: string; files: string[] }
export const PAPER_SIZES: [string, string][] = [
  ["Letter", "US Letter"], ["A4", "A4"], ["A5", "A5"], ["Trade5x8", "5 × 8 in"], ["Trade5_25x8", "5.25 × 8 in"],
  ["Trade5_5x8_5", "5.5 × 8.5 in"], ["Trade6x9", "6 × 9 in"], ["BFormat", "B-format (129 × 198 mm)"],
];

export interface LayoutSegment { text: string; family: "serif" | "sans" | "mono"; bold: boolean; italic: boolean; underline: boolean; strike: boolean; highlight: boolean }
export interface LayoutLine {
  x: number; baseline: number; size: number; segments: LayoutSegment[];
  source: { doc: string; paragraph: number; offset: number; line: number; lines: number } | null;
}
export interface LayoutPage { index: number; items: LayoutLine[]; images: { x: number; y: number; width: number; height: number; src: string }[]; jumps: { x: number; y: number; width: number; height: number; page: number }[]; boxes?: { x: number; y: number; width: number; height: number; top: boolean; right: boolean; bottom: boolean; left: boolean; stroke: number }[] }
export interface PageLayout { width: number; height: number; total_pages: number; first: number; count: number; pages: LayoutPage[]; sections: { label: string; doc_id: string | null; start_page: number; page_count: number }[] }

export interface EbookPreview {
  css: string;
  cover: string | null;
  pages: { file: string; title: string; body: string; in_contents: boolean }[];
}

export interface ImportPreview {
  format: string; format_key: string; medium: string; title: string; author: string; contact: string; draft_date: string;
  documents: { index: number; title: string; kind: string; words: number; paragraphs: number; excerpt: string }[];
  styles: { name: string; count: number; default: string; target: string }[];
  warnings: string[];
}
export interface ImportOptions { path: string; format?: string; split: boolean; style_map: Record<string, string> }
export type { ReviewInfo };
