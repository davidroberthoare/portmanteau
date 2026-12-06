// The editor's schema mirrors RichDocument and allows nothing the model cannot hold
// (migration plan §5.4): paragraphs with a style id, bold/italic/underline/strike/link
// marks, hard breaks, pictures and notes. Anything else that is pasted becomes paragraphs.
import { Extension, Node, type AnyExtension } from "@tiptap/core";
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

export interface SchemaOptions {
  /** The style a paragraph gets when nothing else says (the sheet's default). */
  defaultStyle: string;
  /** The style that follows `styleId` when Enter is pressed at the end of a paragraph. */
  nextStyle: (styleId: string) => string | undefined;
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
      };
    },
  });

/** A picture inside the text. Its file is shown through the asset scheme in a later step. */
const Picture = Node.create({
  name: "image",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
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
    return ["span", { class: "pm-picture", "data-asset": node.attrs.assetId }, `▣ ${node.attrs.altText || node.attrs.caption || "Picture"}`];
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
    return ["sup", { class: "pm-note" }, "note"];
  },
});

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
          const next = o.nextStyle($from.parent.attrs.styleId as string);
          if (!next || next === $from.parent.attrs.styleId) return false;
          return editor.chain().splitBlock().updateAttributes("paragraph", { styleId: next }).run();
        },
      };
    },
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
    // Only web addresses are ever followed; clicking is handled by the editor, not the mark.
    Link.configure({ openOnClick: false, autolink: false, linkOnPaste: true, protocols: ["http", "https"], defaultProtocol: "https" }),
    UndoRedo,
    Picture,
    Note,
    NextStyle(o),
  ];
}
