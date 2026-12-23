// The book's own markup and stylesheet, made ready to draw inside the preview's shadow root.
import type { EbookPreview } from "../api";

export const PAD = 18;
export const GAP = 40;

export const THEMES = {
  light: { paper: "#ffffff", ink: "#111111" },
  sepia: { paper: "#f4ecd8", ink: "#433422" },
  dark: { paper: "#161616", ink: "#cccccc" },
} as const;
export type Theme = keyof typeof THEMES;

/** The book styles its `body`; here each file of the book is a `.leaf` instead. */
export const scopedCss = (css: string) => css.replace(/(^|\n)body \{/g, "$1.leaf {");

/** The exporter escapes the writer's text; this is the second lock on that door. */
export function cleanBody(body: string): DocumentFragment {
  const template = document.createElement("template");
  template.innerHTML = body;
  template.content.querySelectorAll("script, style, iframe, object, embed, link, meta, base, form").forEach((e) => e.remove());
  template.content.querySelectorAll("*").forEach((e) => {
    for (const a of [...e.attributes]) {
      if (a.name.startsWith("on") || /^\s*javascript:/i.test(a.value)) e.removeAttribute(a.name);
    }
  });
  return template.content;
}

/** One `section` for the cover and each file of the book. */
export function sections(book: EbookPreview): HTMLElement[] {
  const make = (file: string, content: Node) => {
    const section = document.createElement("section");
    section.dataset.file = file;
    const leaf = document.createElement("div");
    leaf.className = "leaf";
    leaf.append(content);
    section.append(leaf);
    return section;
  };
  const out = book.pages.map((p) => make(p.file, cleanBody(p.body)));
  if (book.cover) {
    const holder = document.createElement("div");
    holder.className = "cover";
    const img = document.createElement("img");
    img.src = book.cover;
    img.alt = "";
    holder.append(img);
    out.unshift(make("cover.xhtml", holder));
  }
  return out;
}

export const BASE_CSS = `
:host { all: initial; display: block; }
.clip { margin: ${PAD}px; position: relative; overflow: hidden; }
.clip.scroll { overflow: auto; margin: 0; }
.book { line-height: 1.35; overflow-wrap: break-word; }
.paged .book { column-fill: auto; column-gap: ${GAP}px; transform-origin: 0 0; }
.paged section + section { break-before: column; -webkit-column-break-before: always; }
.scroll .book { padding: ${PAD}px; }
.scroll section + section { margin-top: 2em; padding-top: 2em; border-top: 1px dashed #8886; }
img { max-width: 100%; height: auto; }
.paged img { max-height: var(--page-height); object-fit: contain; }
a { color: inherit; }
`;
