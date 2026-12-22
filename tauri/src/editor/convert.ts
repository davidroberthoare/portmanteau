// RichDocument (what Rust stores) <-> ProseMirror JSON (what the editor holds).
// The editor's schema allows nothing the model cannot hold (migration plan §5.4),
// so the two directions are exact inverses for any canonical document.
import type { ImageObject, InlineContent, InlineMark, NoteObject, RichDocument, RichParagraph, TextRun } from "../api";

export interface PmMark {
  type: "bold" | "italic" | "underline" | "strike" | "highlight" | "link" | "comment";
  attrs?: { href?: string; id?: string };
}
export interface PmNode {
  type: string;
  attrs?: Record<string, unknown>;
  content?: PmNode[];
  text?: string;
  marks?: PmMark[];
}
export interface PmDoc {
  type: "doc";
  content: PmNode[];
}

/** The order a text run lists its marks in (the Rust enum's order). */
const MARK_ORDER: InlineMark[] = ["bold", "italic", "underline", "strikethrough", "highlight"];
const TO_PM: Record<InlineMark, PmMark["type"]> = { bold: "bold", italic: "italic", underline: "underline", strikethrough: "strike", highlight: "highlight" };
const FROM_PM: Record<string, InlineMark | undefined> = { bold: "bold", italic: "italic", underline: "underline", strike: "strikethrough", highlight: "highlight" };

const DEFAULT_PADDING = 10;

function imageAttrs(i: ImageObject) {
  return {
    assetId: i.asset_id,
    altText: i.alt_text,
    caption: i.caption,
    width: i.width ?? null,
    height: i.height ?? null,
    align: i.align,
    wrap: i.wrap,
    padding: i.padding,
  };
}

function inlineToPm(c: InlineContent): PmNode | null {
  switch (c.type) {
    case "text": {
      if (c.text === "") return null;
      const marks: PmMark[] = (c.marks ?? []).map((m) => ({ type: TO_PM[m] }));
      if (c.link) marks.push({ type: "link", attrs: { href: c.link } });
      for (const id of c.comments ?? []) marks.push({ type: "comment", attrs: { id } });
      return marks.length ? { type: "text", text: c.text, marks } : { type: "text", text: c.text };
    }
    case "hard_break":
      return { type: "hardBreak" };
    case "image":
      return { type: "image", attrs: imageAttrs(c) };
    case "note":
      return { type: "note", attrs: { content: c.content } };
    default:
      return null;
  }
}

export function toTipTap(doc: RichDocument): PmDoc {
  return {
    type: "doc",
    content: doc.paragraphs.map((p): PmNode => {
      const content = p.content.map(inlineToPm).filter((n): n is PmNode => n !== null);
      const attrs = { styleId: p.style_id, ...(p.parallel ? { parallel: true } : {}) };
      return content.length ? { type: "paragraph", attrs, content } : { type: "paragraph", attrs };
    }),
  };
}

function imageFromPm(a: Record<string, unknown>): InlineContent {
  const out: Record<string, unknown> = { type: "image", asset_id: a.assetId, alt_text: a.altText ?? "", caption: a.caption ?? "" };
  if (typeof a.width === "number") out.width = a.width;
  if (typeof a.height === "number") out.height = a.height;
  if (a.align && a.align !== "center") out.align = a.align;
  if (a.wrap === true) out.wrap = true;
  if (typeof a.padding === "number" && a.padding !== DEFAULT_PADDING) out.padding = a.padding;
  return out as unknown as InlineContent;
}

function sameFormat(a: TextRun, b: TextRun): boolean {
  return (a.link ?? null) === (b.link ?? null) && JSON.stringify(a.comments ?? []) === JSON.stringify(b.comments ?? []) && JSON.stringify(a.marks ?? []) === JSON.stringify(b.marks ?? []);
}

function textFromPm(n: PmNode): InlineContent & { type: "text" } {
  const marks: InlineMark[] = [];
  let link: string | undefined;
  const comments = new Set<string>();
  for (const m of n.marks ?? []) {
    if (m.type === "link") link = m.attrs?.href;
    else if (m.type === "comment") { if (m.attrs?.id) comments.add(m.attrs.id); }
    else {
      const mark = FROM_PM[m.type];
      if (mark) marks.push(mark);
    }
  }
  marks.sort((a, b) => MARK_ORDER.indexOf(a) - MARK_ORDER.indexOf(b));
  const run: Record<string, unknown> = { type: "text", text: n.text ?? "" };
  if (marks.length) run.marks = marks;
  if (link) run.link = link;
  if (comments.size) run.comments = [...comments].sort();
  return run as unknown as InlineContent & { type: "text" };
}

export function fromTipTap(doc: PmDoc): RichDocument {
  const paragraphs: RichParagraph[] = doc.content.map((p) => {
    const content: InlineContent[] = [];
    for (const n of p.content ?? []) {
      let item: InlineContent;
      switch (n.type) {
        case "text": item = textFromPm(n); break;
        case "hardBreak": item = { type: "hard_break" }; break;
        case "image": item = imageFromPm(n.attrs ?? {}); break;
        case "note": item = { type: "note", content: (n.attrs?.content as NoteObject["content"]) ?? { paragraphs: [] } }; break;
        default: continue;
      }
      const last = content[content.length - 1];
      if (item.type === "text" && last?.type === "text" && sameFormat(last, item)) last.text += item.text;
      else content.push(item);
    }
    const style_id = String(p.attrs?.styleId ?? "body");
    return { style_id, content, ...(p.attrs?.parallel ? { parallel: true } : {}) };
  });
  return { paragraphs };
}
