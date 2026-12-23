// The editor's schema mirrors RichDocument and allows nothing the model cannot hold
// (migration plan §5.4): paragraphs with a style id, bold/italic/underline/strike/link
// marks, hard breaks, pictures and notes. Anything else that is pasted becomes paragraphs.
import { Extension, Mark, Node, type AnyExtension } from "@tiptap/core";
import Bold from "@tiptap/extension-bold";
import Document from "@tiptap/extension-document";
import HardBreak from "@tiptap/extension-hard-break";
import Italic from "@tiptap/extension-italic";
import Link from "@tiptap/extension-link";
import Paragraph from "@tiptap/extension-paragraph";
import Strike from "@tiptap/extension-strike";
import Text from "@tiptap/extension-text";
import Underline from "@tiptap/extension-underline";
import { UndoRedo } from "@tiptap/extensions";
import { Plugin } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { transport } from "../api/transport";
import { Checks } from "./checks";
import { linkPieces } from "./pasteLinks";
import { Find } from "./find";

export interface SchemaOptions {
  /** The style a paragraph gets when nothing else says (the sheet's default). */
  defaultStyle: string;
  /** The style that follows `styleId` when Enter is pressed at the end of a paragraph. */
  nextStyle: (styleId: string) => string | undefined;
  /** Present in scripts: Tab and Ctrl+1…8 change the style; the cue popup takes keys first. */
  /** Called after Enter at the end of a scene or chapter heading, with that paragraph's index. */
  headingSplit?: (index: number) => void;
  script?: {
    cycle: (current: string, direction: 1 | -1) => string;
    byNumber: (number: number) => string | undefined;
    cue: () => CueKeys | null;
  };
}

/** What the cue popup does with keys while it is open. */
export interface CueKeys {
  move: (by: 1 | -1) => void;
  accept: () => void;
  dismiss: () => void;
}

const Para = (o: SchemaOptions) =>
  Paragraph.extend({
    addAttributes() {
      return {
        styleId: {
          default: o.defaultStyle,
          parseHTML: (el: HTMLElement) => el.getAttribute("data-style") ?? o.defaultStyle,
          renderHTML: (attrs: Record<string, unknown>) => ({ "data-style": attrs.styleId as string }),
        },
        parallel: {
          default: false,
          parseHTML: (el: HTMLElement) => el.hasAttribute("data-parallel"),
          renderHTML: (attrs: Record<string, unknown>) => (attrs.parallel ? { "data-parallel": "true" } : {}),
        },
      };
    },
  });

/** A tiny anchor, drawn so no font has to carry the glyph. */
const ANCHOR_SVG = '<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="3.5" r="1.6"/><path d="M8 5.2v8.3M5 8h6M2.5 10.5c.4 2 2.7 3 5.5 3s5.1-1 5.5-3"/></svg>';

/** The attributes of the `img` that shows a picture (sizes are in points; --pt is the editor's pixels per point, zoom included). */
function pictureAttributes(a: Record<string, unknown>): Record<string, string> {
  const size = `${a.width ? `width:calc(${a.width}*var(--pt));` : ""}${a.height ? `height:calc(${a.height}*var(--pt));` : ""}`;
  return { src: transport().assetUrl(String(a.assetId)), alt: String(a.altText || a.caption || ""), title: String(a.caption || ""), "data-align": String(a.align), "data-wrap": String(a.wrap), style: size };
}

/** A picture inside the text. Its file is shown through the asset scheme in a later step. */
const Picture = Node.create({
  name: "image",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return {
      assetId: { default: "" },
      altText: { default: "" },
      caption: { default: "" },
      width: { default: null },
      height: { default: null },
      align: { default: "center" },
      wrap: { default: false },
      padding: { default: 10 },
    };
  },
  parseHTML() {
    return []; // pasted <img> is dropped: pictures come in through Insert › Image
  },
  renderHTML({ node }) {
    const a = node.attrs;
    return ["img", { class: "pm-picture", ...pictureAttributes(a) }];
  },
  // The picture sits in a wrapper that also carries a small anchor mark, so a picture alone on an
  // otherwise empty-looking line is not deleted by mistake. Dragging the wrapper moves the picture.
  addNodeView() {
    return ({ node: first }) => {
      const dom = document.createElement("span");
      const img = document.createElement("img");
      img.className = "pm-picture";
      img.draggable = false;
      const anchor = document.createElement("span");
      anchor.className = "pm-anchor";
      anchor.setAttribute("aria-hidden", "true");
      anchor.innerHTML = ANCHOR_SVG;
      dom.append(img, anchor);
      const paint = (attrs: Record<string, unknown>) => {
        dom.className = "pm-pic";
        dom.dataset.align = String(attrs.align);
        dom.dataset.wrap = String(attrs.wrap);
        dom.setAttribute("style", `--pad:calc(${attrs.padding}*var(--pt));`);
        for (const [k, v] of Object.entries(pictureAttributes(attrs))) img.setAttribute(k, String(v));
      };
      paint(first.attrs);
      return {
        dom,
        update: (next) => {
          if (next.type.name !== "image") return false;
          paint(next.attrs);
          return true;
        },
      };
    };
  },
});

/** A footnote or endnote marker; it holds the note's own RichDocument as an attribute. */
const Note = Node.create({
  name: "note",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { content: { default: { paragraphs: [] } } };
  },
  parseHTML() {
    return [];
  },
  renderHTML() {
    return ["sup", { class: "pm-note", title: "Note" }];
  },
});

/** The styles that open a scene or a chapter: a new document may start at one. */
export const HEADINGS = new Set(["scene-heading", "chapter-heading"]);

/** Enter at the end of a paragraph starts the next style of the style sheet. */
const NextStyle = (o: SchemaOptions) =>
  Extension.create({
    name: "nextStyle",
    priority: 1000,
    addKeyboardShortcuts() {
      return {
        Enter: ({ editor }) => {
          const { selection } = editor.state;
          const { $from } = selection;
          if (!selection.empty || $from.parent.type.name !== "paragraph") return false;
          if ($from.parentOffset !== $from.parent.content.size) return false;
          const style = $from.parent.attrs.styleId as string;
          const next = o.nextStyle(style);
          const split = o.headingSplit && HEADINGS.has(style) && $from.parent.textContent.trim() !== "" && $from.index(0) > 0 ? $from.index(0) : -1;
          if (split >= 0) {
            const done = editor.chain().splitBlock().updateAttributes("paragraph", { styleId: next && next !== style ? next : o.defaultStyle }).run();
            if (done) o.headingSplit?.(split);
            return done;
          }
          if (!next || next === style) return false;
          return editor.chain().splitBlock().updateAttributes("paragraph", { styleId: next }).run();
        },
      };
    },
  });

/** Sets the style of every paragraph the selection touches. */
function setStyle(editor: import("@tiptap/core").Editor, styleId: string): boolean {
  const { state, view } = editor;
  const tr = state.tr;
  state.doc.nodesBetween(state.selection.from, state.selection.to, (node, pos) => {
    if (node.type.name === "paragraph") tr.setNodeMarkup(pos, undefined, { ...node.attrs, styleId });
    return false;
  });
  view.dispatch(tr);
  return true;
}

/** `FADE IN:` opens a script on the left, where every other transition sits on the right (the exporters follow the same rule). */
const OpeningTransition = Extension.create({
  name: "openingTransition",
  addProseMirrorPlugins() {
    return [
      new Plugin({
        props: {
          decorations: (state) => {
            const found: Decoration[] = [];
            state.doc.forEach((node, pos) => {
              if (node.attrs.styleId === "transition" && node.textContent.trimStart().toUpperCase().startsWith("FADE IN")) {
                found.push(Decoration.node(pos, pos + node.nodeSize, { style: "text-align: left" }));
              }
            });
            return DecorationSet.create(state.doc, found);
          },
        },
      }),
    ];
  },
});

/** Pasting one line of plain text that holds web addresses links them (a lone address over a selection is the Link mark's own job). */
const PasteLinks = Extension.create({
  name: "pasteLinks",
  priority: 1200,
  addProseMirrorPlugins() {
    const editor = this.editor;
    return [
      new Plugin({
        props: {
          handlePaste: (_view, event) => {
            const data = event.clipboardData;
            const text = data?.getData("text/plain") ?? "";
            if (!text || text.includes("\n") || data?.getData("text/html")) return false;
            const pieces = linkPieces(text);
            if (!pieces.some((p) => p.href)) return false;
            if (!editor.state.selection.empty && pieces.length === 1) return false;
            editor.commands.insertContent(pieces.map((p) => (p.href ? { type: "text", text: p.text, marks: [{ type: "link", attrs: { href: p.href } }] } : { type: "text", text: p.text })));
            return true;
          },
        },
      }),
    ];
  },
});

/** Tab, Shift+Tab and Ctrl+digit; in prose Tab writes a tab as the egui editor does. */
const Keys = (o: SchemaOptions) =>
  Extension.create({
    name: "pmKeys",
    priority: 1100,
    addKeyboardShortcuts() {
      const s = o.script;
      const current = (e: import("@tiptap/core").Editor) => (e.state.selection.$from.parent.attrs.styleId as string) ?? o.defaultStyle;
      const keys: Record<string, (a: { editor: import("@tiptap/core").Editor }) => boolean> = {};
      if (s) {
        keys.Tab = ({ editor }) => setStyle(editor, s.cycle(current(editor), 1));
        keys["Shift-Tab"] = ({ editor }) => setStyle(editor, s.cycle(current(editor), -1));
        for (let n = 1; n <= 8; n++) {
          keys[`Mod-${n}`] = ({ editor }) => {
            const id = s.byNumber(n);
            return id ? setStyle(editor, id) : false;
          };
        }
        const cue = (f: (c: CueKeys) => void) => () => {
          const c = s.cue();
          if (!c) return false;
          f(c);
          return true;
        };
        keys.ArrowDown = cue((c) => c.move(1));
        keys.ArrowUp = cue((c) => c.move(-1));
        keys.Enter = cue((c) => c.accept());
        keys.Escape = cue((c) => c.dismiss());
      } else {
        keys.Tab = ({ editor }) => editor.commands.insertContent("\t");
        keys["Shift-Tab"] = ({ editor }) => {
          // Take one tab, or up to four spaces, off the start of the paragraph.
          const { $from } = editor.state.selection;
          const start = $from.start();
          const lead = /^(\t| {1,4})/.exec($from.parent.textContent)?.[0];
          if (!lead) return true;
          editor.view.dispatch(editor.state.tr.delete(start, start + lead.length));
          return true;
        };
      }
      keys["Mod-Alt-m"] = ({ editor }) => editor.view.dom.dispatchEvent(new CustomEvent("pm-comment")) || true;
      keys["Mod-k"] = ({ editor }) => editor.view.dom.dispatchEvent(new CustomEvent("pm-link")) || true;
      return keys;
    },
  });

/** A marker-pen background (exports paint it yellow). */
const Highlight = Mark.create({
  name: "highlight",
  parseHTML: () => [{ tag: "mark" }],
  renderHTML: () => ["mark", { class: "pm-highlight" }, 0],
  addKeyboardShortcuts() {
    return { "Mod-Shift-h": () => this.editor.commands.toggleMark(this.name) };
  },
});

/** Points the text at a comment kept on the document. Several can lie on the same text (`excludes: ""`); never printed. */
export const Comment = Mark.create({
  name: "comment",
  inclusive: false,
  excludes: "",
  addAttributes() {
    return { id: { default: "", parseHTML: (el: HTMLElement) => el.getAttribute("data-comment-id") ?? "", renderHTML: (a: Record<string, unknown>) => ({ "data-comment-id": a.id as string }) } };
  },
  parseHTML: () => [{ tag: "span[data-comment-id]" }],
  renderHTML: ({ HTMLAttributes }) => ["span", { ...HTMLAttributes, class: "pm-comment" }, 0],
});

export function extensions(o: SchemaOptions): AnyExtension[] {
  return [
    Document,
    Text,
    Para(o),
    HardBreak,
    Bold,
    Italic,
    Underline,
    Strike,
    Highlight,
    Comment,
    // Only web addresses are ever followed; clicking is handled by the editor, not the mark.
    Link.configure({ openOnClick: false, autolink: false, linkOnPaste: true, protocols: ["http", "https", { scheme: "item" }, { scheme: "note" }], defaultProtocol: "https" }),
    UndoRedo,
    Picture,
    Note,
    NextStyle(o),
    OpeningTransition,
    Keys(o),
    Checks,
    Find,
    PasteLinks,
  ];
}
