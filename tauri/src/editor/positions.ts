// The only place that converts text positions (migration plan §5.5).
//
// Rust counts in three ways: UTF-8 bytes inside a paragraph (grammar, spelling), Unicode
// characters inside a paragraph (notes) or in the whole document (find), where a picture,
// a note marker and a line break are one character each and paragraphs are joined by one
// "\n". JavaScript strings and ProseMirror count UTF-16 units; a node that is not text
// (picture, note, hard break) is one position. Nothing else may do this arithmetic.
import type { Node as PmNode } from "@tiptap/pm/model";

/** Which text a Rust offset counts in. */
export type Counting =
  /** `RichParagraph::text_only` (grammar, spelling): pictures and notes are nothing, a line break is "\n"; offsets are bytes. */
  | "plain-bytes"
  /** `RichParagraph::editor_text` (notes, find, caret): pictures, notes and line breaks are one character; offsets are characters. */
  | "editor-chars";

interface Piece {
  /** Offset inside the paragraph's content, in ProseMirror units. */
  at: number;
  /** Width in ProseMirror units. */
  size: number;
  /** The text of a text node; objects and breaks have none. */
  text?: string;
  kind: "text" | "break" | "object";
}

const pieces = (paragraph: PmNode): Piece[] => {
  const out: Piece[] = [];
  paragraph.forEach((child, at) => {
    if (child.isText) out.push({ at, size: child.nodeSize, text: child.text ?? "", kind: "text" });
    else out.push({ at, size: child.nodeSize, kind: child.type.name === "hardBreak" ? "break" : "object" });
  });
  return out;
};

const utf8 = (cp: number) => (cp < 0x80 ? 1 : cp < 0x800 ? 2 : cp < 0x10000 ? 3 : 4);

/** How far a piece reaches in the counting: bytes or characters. */
function width(piece: Piece, counting: Counting): number {
  if (piece.kind === "break") return 1;
  if (piece.kind === "object") return counting === "plain-bytes" ? 0 : 1;
  let n = 0;
  for (const ch of piece.text!) n += counting === "plain-bytes" ? utf8(ch.codePointAt(0)!) : 1;
  return n;
}

/** The ProseMirror position of the start of paragraph `index`'s content. */
export function paragraphStart(doc: PmNode, index: number): number {
  let pos = 0;
  for (let i = 0; i < index && i < doc.childCount; i++) pos += doc.child(i).nodeSize;
  return pos + 1;
}

/**
 * The position for `offset` inside paragraph `index`. An offset in the middle of a character
 * (a byte inside "é") lands before it; one past the end lands at the paragraph's end. At the
 * edge of a picture or note, the position before the object is used.
 */
export function toPmPos(doc: PmNode, index: number, offset: number, counting: Counting): number {
  const start = paragraphStart(doc, Math.min(index, doc.childCount - 1));
  const paragraph = doc.child(Math.min(index, doc.childCount - 1));
  let left = Math.max(0, offset);
  let at = 0;
  for (const piece of pieces(paragraph)) {
    const w = width(piece, counting);
    if (piece.kind === "text") {
      if (left < w) {
        // Inside this text: step through its characters.
        let units = 0;
        for (const ch of piece.text!) {
          const cw = counting === "plain-bytes" ? utf8(ch.codePointAt(0)!) : 1;
          if (left < cw) return start + piece.at + units;
          left -= cw;
          units += ch.length;
        }
      }
      left -= w;
      at = piece.at + piece.size;
    } else {
      if (left < w) return start + piece.at;
      left -= w;
      at = piece.at + piece.size;
    }
  }
  return start + at;
}

/** Inverse of `toPmPos` for a position inside a paragraph. */
export function fromPmPos(doc: PmNode, pos: number, counting: Counting): { paragraph: number; offset: number } {
  let index = 0;
  let start = 0;
  for (; index < doc.childCount; index++) {
    const end = start + doc.child(index).nodeSize;
    if (pos < end || index === doc.childCount - 1) break;
    start = end;
  }
  const paragraph = doc.child(index);
  const inside = Math.max(0, Math.min(pos - start - 1, paragraph.content.size));
  let offset = 0;
  for (const piece of pieces(paragraph)) {
    if (inside >= piece.at + piece.size) {
      offset += width(piece, counting);
      continue;
    }
    if (piece.kind === "text") {
      let units = inside - piece.at;
      for (const ch of piece.text!) {
        if (units <= 0) break;
        offset += counting === "plain-bytes" ? utf8(ch.codePointAt(0)!) : 1;
        units -= ch.length;
      }
    }
    break;
  }
  return { paragraph: index, offset };
}

/** A document-wide character offset (find results) as a position: paragraphs are joined by one "\n". */
export function docCharToPmPos(doc: PmNode, char: number): number {
  let left = Math.max(0, char);
  for (let i = 0; i < doc.childCount; i++) {
    const length = charLength(doc.child(i));
    if (left <= length) return toPmPos(doc, i, left, "editor-chars");
    left -= length + 1;
  }
  return doc.content.size - 1;
}

/** Inverse of `docCharToPmPos`. */
export function pmPosToDocChar(doc: PmNode, pos: number): number {
  const { paragraph, offset } = fromPmPos(doc, pos, "editor-chars");
  let total = 0;
  for (let i = 0; i < paragraph; i++) total += charLength(doc.child(i)) + 1;
  return total + offset;
}

const charLength = (paragraph: PmNode) => pieces(paragraph).reduce((n, p) => n + width(p, "editor-chars"), 0);

/** A byte range inside a paragraph (a grammar issue) as a ProseMirror range. */
export function byteRangeToPm(doc: PmNode, index: number, from: number, to: number): { from: number; to: number } {
  return { from: toPmPos(doc, index, from, "plain-bytes"), to: toPmPos(doc, index, to, "plain-bytes") };
}
