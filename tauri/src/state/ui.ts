import { create } from "zustand";

/** The pages of the app, in rail order (same as the egui `View`). */
export const VIEWS = ["write", "search", "corkboard", "outline", "research", "database", "history", "compile", "project", "settings", "agent"] as const;
export type View = (typeof VIEWS)[number];

const WIDTHS_KEY = "portmanteau.panelWidths";
const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

function loadWidths(): { binder: number; inspector: number; split: number } {
  try {
    const w = JSON.parse(localStorage.getItem(WIDTHS_KEY) ?? "{}") as { binder?: number; inspector?: number; split?: number };
    return { binder: clamp(w.binder ?? 260, 160, 520), inspector: clamp(w.inspector ?? 300, 200, 560), split: w.split ? clamp(w.split, 340, 1600) : 0 };
  } catch {
    return { binder: 260, inspector: 300, split: 0 };
  }
}

interface UiState {
  view: View;
  selectedId: string | null;
  collapsed: Set<string>;
  binderWidth: number;
  inspectorWidth: number;
  /** The second page's width in pixels; 0 = half of the room (the default). */
  splitWidth: number;
  /** A short message in the status bar (project saved, a failure, …). */
  message: { text: string; error: boolean; action?: { label: string; run: () => void } } | null;
  say: (text: string, error?: boolean, action?: { label: string; run: () => void }) => void;
  /** Grammar marks in the editor (English only); spelling marks are always on. */
  grammar: boolean;
  /** Focus mode: only the writing, no side panels. */
  /** The format last chosen on the Compile page (the top bar's Compile button repeats it). */
  compileFormat: string;
  setCompileFormat: (f: string) => void;
  /** Second editor beside the first (Write), its document (null = follow the binder), and the editor kept beside other pages. */
  split: boolean;
  splitDoc: string | null;
  pinned: boolean;
  setSplit: (on: boolean) => void;
  setSplitDoc: (id: string | null) => void;
  setPinned: (on: boolean) => void;
  focus: boolean;
  setFocus: (on: boolean) => void;
  /** A database item a link asked for; the Database page selects it once. */
  itemToOpen: string | null;
  setItemToOpen: (id: string | null) => void;
  /** The statistics window. */
  statsOpen: boolean;
  importOpen: boolean;
  setImportOpen: (open: boolean) => void;
  setStatsOpen: (open: boolean) => void;
  toggleGrammar: () => void;
  /** The spelling and grammar panel beside the page. */
  commentsOpen: boolean;
  setCommentsOpen: (open: boolean) => void;
  /** A comment being written but not yet saved: the document and the text it will be on. */
  commentDraft: { docId: string; from: number; to: number } | null;
  setCommentDraft: (draft: { docId: string; from: number; to: number } | null) => void;
  /** A comment the panel should bring into view (double-clicked in the text). */
  commentFocus: string | null;
  setCommentFocus: (id: string | null) => void;
  checksOpen: boolean;
  setChecksOpen: (open: boolean) => void;
  /** Text handed to the Search page from the top bar, and a match the editor should select once its document has loaded. */
  searchText: string;
  setSearchText: (t: string) => void;
  reveal: { docId: string; start: number; end: number } | null;
  setReveal: (r: { docId: string; start: number; end: number } | null) => void;
  /** The editor should put its caret here once the document is open (a click in the Paged view). */
  caretAt: { docId: string; paragraph: number; offset: number } | null;
  setCaretAt: (c: { docId: string; paragraph: number; offset: number } | null) => void;
  setView: (v: View) => void;
  select: (id: string | null) => void;
  /** The document last chosen outside Research: what the pinned editor shows beside other pages. */
  writingId: string | null;
  toggleCollapsed: (id: string) => void;
  /** Dragging a panel edge; `commit` remembers the width for the next launch. */
  resize: (panel: "binder" | "inspector" | "split", width: number, commit?: boolean) => void;
}

const SESSION_KEY = "pm-session";
/** The last page and document, kept so the next start opens where the writer left off. */
export function savedSession(): { view?: View; doc?: string | null } {
  try { return JSON.parse(localStorage.getItem(SESSION_KEY) ?? "{}"); } catch { return {}; }
}
function remember(part: { view?: View; doc?: string | null }) {
  try { localStorage.setItem(SESSION_KEY, JSON.stringify({ ...savedSession(), ...part })); } catch { /* no storage: nothing to remember */ }
}

export const useUi = create<UiState>((set, get) => ({
  view: "write",
  searchText: "",
  setSearchText: (searchText) => set({ searchText }),
  reveal: null,
  setReveal: (reveal) => set({ reveal }),
  caretAt: null,
  setCaretAt: (caretAt) => set({ caretAt }),
  selectedId: null,
  collapsed: new Set(),
  ...(() => {
    const w = loadWidths();
    return { binderWidth: w.binder, inspectorWidth: w.inspector, splitWidth: w.split };
  })(),
  message: null,
  grammar: false,
  statsOpen: false,
  focus: false,
  itemToOpen: null,
  setItemToOpen: (itemToOpen) => set({ itemToOpen }),
  setFocus: (focus) => set({ focus }),
  split: false,
  splitDoc: null,
  pinned: false,
  setSplit: (split) => set({ split }),
  setSplitDoc: (splitDoc) => set({ splitDoc }),
  setPinned: (pinned) => set({ pinned }),
  compileFormat: "PDF",
  setCompileFormat: (compileFormat) => set({ compileFormat }),
  importOpen: false,
  setImportOpen: (importOpen) => set({ importOpen }),
  setStatsOpen: (statsOpen) => set({ statsOpen }),
  toggleGrammar: () => set((s) => ({ grammar: !s.grammar })),
  commentsOpen: false,
  setCommentsOpen: (commentsOpen) => set(commentsOpen ? { commentsOpen } : { commentsOpen, commentDraft: null }),
  commentDraft: null,
  setCommentDraft: (commentDraft) => set({ commentDraft }),
  commentFocus: null,
  setCommentFocus: (commentFocus) => set({ commentFocus }),
  checksOpen: false,
  setChecksOpen: (checksOpen) => set({ checksOpen }),
  say: (text, error = false, action) => set({ message: { text, error, action } }),
  setView: (view) => {
    const s = get();
    // Leaving Research: the other pages go back to what was being written, not the note.
    const back = s.view === "research" && view !== "research";
    set(back ? { view, selectedId: s.writingId } : { view });
    remember(back ? { view, doc: s.writingId } : { view });
  },
  writingId: null,
  select: (selectedId) => { set((s) => ({ selectedId, writingId: s.view === "research" ? s.writingId : selectedId })); remember({ doc: selectedId }); },
  toggleCollapsed: (id) =>
    set((s) => {
      const next = new Set(s.collapsed);
      if (!next.delete(id)) next.add(id);
      return { collapsed: next };
    }),
  resize: (panel, width, commit = false) => {
    const w = panel === "binder" ? clamp(width, 160, 520) : panel === "split" ? clamp(width, 340, 1600) : clamp(width, 200, 560);
    set(panel === "binder" ? { binderWidth: w } : panel === "split" ? { splitWidth: w } : { inspectorWidth: w });
    if (commit) {
      const s = get();
      localStorage.setItem(WIDTHS_KEY, JSON.stringify({ binder: s.binderWidth, inspector: s.inspectorWidth, split: s.splitWidth }));
    }
  },
}));
