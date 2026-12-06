import { invoke } from "@tauri-apps/api/core";
import { Editor, Extension, Mark, Node } from "@tiptap/core";
import { Plugin } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import StarterKit from "@tiptap/starter-kit";
import Underline from "@tiptap/extension-underline";
import "./style.css";

interface ApiResponse { ok: boolean; command: string; message: string; data: any }

const api = async (command: string, payload: object = {}): Promise<ApiResponse> =>
  invoke<ApiResponse>("execute", { command, payload });

// Inline grey chip for pictures (not editable, not saved as text).
const Placeholder = Node.create({
  name: "placeholder", group: "inline", inline: true, atom: true,
  addAttributes() { return { label: { default: "Picture" } }; },
  parseHTML() { return [{ tag: "span.ph" }]; },
  renderHTML({ node }) { return ["span", { class: "ph" }, node.attrs.label]; },
  renderText() { return ""; },
});

// Footnote: a numbered marker (CSS counter) that carries its own text.
const Note = Node.create({
  name: "note", group: "inline", inline: true, atom: true,
  addAttributes() { return { text: { default: "" } }; },
  parseHTML() { return [{ tag: "span.note" }]; },
  renderHTML({ node }) { return ["span", { class: "note", title: node.attrs.text }]; },
  renderText() { return ""; },
});

// Parallel text: two side-by-side columns, each holding ordinary paragraphs.
const Column = Node.create({
  name: "column", content: "paragraph+", isolating: true,
  parseHTML() { return [{ tag: "div.col" }]; },
  renderHTML() { return ["div", { class: "col" }, 0]; },
});
const Parallel = Node.create({
  name: "parallel", group: "block", content: "column column", isolating: true, defining: true,
  parseHTML() { return [{ tag: "div.parallel" }]; },
  renderHTML() { return ["div", { class: "parallel" }, 0]; },
});

const Highlight = Mark.create({
  name: "highlight",
  addAttributes() { return { color: { default: "#fff2a8" } }; },
  parseHTML() { return [{ tag: "mark" }]; },
  renderHTML({ HTMLAttributes }) { return ["mark", { style: `background:${HTMLAttributes.color}` }, 0]; },
});
const InlineBox = Mark.create({
  name: "box",
  parseHTML() { return [{ tag: "span.box" }]; },
  renderHTML() { return ["span", { class: "box" }, 0]; },
});

// Every paragraph carries a style id; the look comes from CSS rules per id.
const ParagraphStyles = Extension.create({
  name: "paragraphStyles",
  addGlobalAttributes() {
    return [{ types: ["paragraph"], attributes: { styleId: {
      default: "body",
      parseHTML: (el) => el.getAttribute("data-style") ?? "body",
      renderHTML: (a) => ({ "data-style": a.styleId }),
    } } }];
  },
});

// Spelling and grammar indicators: only the UI. Fake word list and patterns.
const MISSPELT = new Set(["teh", "recieve", "wich", "seperate", "definately", "tomorow", "lanturn"]);
const GRAMMAR: RegExp[] = [/\b(\w+)\s+\1\b/gi, /\b(could|should|would) of\b/gi, /\ba (?=[aeiou]\w)/gi];
function scan(doc: any): DecorationSet {
  const out: Decoration[] = [];
  doc.descendants((node: any, pos: number) => {
    if (!node.isTextblock) return true;
    const text = node.textBetween(0, node.content.size, undefined, "\uFFFC");
    for (const m of text.matchAll(/[A-Za-z']+/g))
      if (MISSPELT.has(m[0].toLowerCase()))
        out.push(Decoration.inline(pos + 1 + m.index!, pos + 1 + m.index! + m[0].length, { class: "spell" }));
    for (const re of GRAMMAR)
      for (const m of text.matchAll(re))
        out.push(Decoration.inline(pos + 1 + m.index!, pos + 1 + m.index! + m[0].length, { class: "grammar" }));
    return false;
  });
  return DecorationSet.create(doc, out);
}
const Checker = Extension.create({
  name: "checker",
  addProseMirrorPlugins() {
    return [new Plugin({
      state: {
        init: (_c, st) => scan(st.doc),
        apply: (tr, old) => (tr.getMeta("rescan") ? scan(tr.doc) : old.map(tr.mapping, tr.doc)),
      },
      props: { decorations(st) { return this.getState(st); } },
    })];
  },
});

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const editor = new Editor({
  element: $("editor"),
  extensions: [StarterKit.configure({ heading: false, blockquote: false, bulletList: false,
    orderedList: false, listItem: false, codeBlock: false, code: false, horizontalRule: false }),
    Underline, Placeholder, Note, Column, Parallel, Highlight, InlineBox, ParagraphStyles, Checker],
  content: "",
  editable: false,
  editorProps: { attributes: { spellcheck: "false" } },
  onUpdate: refresh,
  onSelectionUpdate: refresh,
});

let currentId: string | null = null;

function refresh() {
  const text = editor.getText({ blockSeparator: "\n" }).trim();
  const words = text ? text.split(/\s+/).length : 0;
  $("words").textContent = `${words} words`;
  document.querySelectorAll<HTMLButtonElement>("#toolbar button[data-cmd]").forEach((b) =>
    b.classList.toggle("active", editor.isActive(b.dataset.cmd!)));
}

// RichDocument -> TipTap JSON.
function toTipTap(content: any): any {
  const paragraphs = (content?.paragraphs ?? []).map((p: any) => {
    const nodes: any[] = [];
    for (const item of p.content ?? []) {
      if (item.type === "text") {
        if (!item.text) continue;
        const marks = (item.marks ?? []).map((m: string) => ({
          type: { bold: "bold", italic: "italic", underline: "underline", strikethrough: "strike" }[m] ?? m,
        }));
        nodes.push({ type: "text", text: item.text, ...(marks.length ? { marks } : {}) });
      } else if (item.type === "hard_break") {
        nodes.push({ type: "hardBreak" });
      } else if (item.type === "image") {
        nodes.push({ type: "placeholder", attrs: { label: item.alt_text ? `Picture: ${item.alt_text}` : "Picture" } });
      } else if (item.type === "note") {
        const text = (item.content?.paragraphs ?? [])
          .map((q: any) => (q.content ?? []).map((r: any) => r.text ?? "").join("")).join("\n");
        nodes.push({ type: "note", attrs: { text } });
      }
    }
    const attrs = { styleId: p.style_id ?? "body" };
    return nodes.length ? { type: "paragraph", attrs, content: nodes } : { type: "paragraph", attrs };
  });
  return { type: "doc", content: paragraphs.length ? paragraphs : [{ type: "paragraph" }] };
}

function showMessage(text: string | null) {
  const m = $("message");
  m.hidden = text === null;
  m.textContent = text ?? "";
  $("editor").hidden = text !== null;
}

async function open(doc: any, row: HTMLElement) {
  document.querySelectorAll("#list .sel").forEach((e) => e.classList.remove("sel"));
  row.classList.add("sel");
  const res = await api("document.get", { id: doc.id });
  if (!res.ok) { $("status").textContent = res.message; return; }
  currentId = doc.medium === "Prose" ? doc.id : null; // saving a script as text would re-guess its styles
  $("paper").className = doc.medium === "Prose" ? "prose" : "script";
  showMessage(null);
  editor.commands.setContent(toTipTap(res.data.content), false);
  editor.setEditable(true);
  editor.view.dispatch(editor.state.tr.setMeta("rescan", true).setMeta("addToHistory", false));
  editor.commands.focus("start");
  $("title").textContent = `Portmanteau · ${res.data.title || "Untitled"}`;
  $("status").textContent = "";
  refresh();
}

async function loadList() {
  let res: ApiResponse;
  let offline = false;
  try { res = await api("document.list"); } catch { offline = true; res = { ok: false, command: "", message: "", data: [] }; }
  const list = $("list");
  list.innerHTML = "";
  const docs: any[] = res.data ?? [];
  const lab = document.createElement("div");
  lab.className = "item lab";
  lab.textContent = "★ Styles lab (demo)";
  lab.onclick = () => openLab(lab);
  list.appendChild(lab);
  if (offline) openLab(lab); // plain browser, no Rust side: show the lab only
  const depth = (d: any) => { let n = 0, p = d.parent; while (p) { n++; p = docs.find((x) => x.id === p)?.parent; } return n; };
  for (const d of docs) {
    const row = document.createElement("div");
    row.className = "item" + (d.kind === "Folder" ? " folder" : "");
    row.style.paddingLeft = `${14 + depth(d) * 14}px`;
    row.textContent = d.title || "Untitled";
    if (d.kind !== "Folder") row.onclick = () => open(d, row);
    list.appendChild(row);
  }
}

$("save").onclick = async () => {
  if (!currentId) { $("status").textContent = "Nothing to save here"; return; }
  const text = editor.getText({ blockSeparator: "\n" });
  const res = await api("document.update", { id: currentId, text });
  $("status").textContent = res.ok ? "Saved (plain text; styles dropped)" : res.message;
};

document.querySelectorAll<HTMLButtonElement>("#toolbar button[data-cmd]").forEach((b) => {
  b.onmousedown = (e) => e.preventDefault(); // keep editor focus
  b.onclick = () => {
    const c = editor.chain().focus() as any;
    ({ bold: () => c.toggleBold(), italic: () => c.toggleItalic(), underline: () => c.toggleUnderline() }
      [b.dataset.cmd!] as () => any)().run();
  };
});

showMessage("Pick a document on the left");
loadList();

// ---- Styles lab: a fixed demonstration document -------------------------
const t = (text: string, ...marks: any[]) => ({ type: "text", text, ...(marks.length ? { marks } : {}) });
const p = (styleId: string, ...c: any[]) => ({ type: "paragraph", attrs: { styleId }, content: c });
const hl = (color: string) => ({ type: "highlight", attrs: { color } });
const note = (text: string) => ({ type: "note", attrs: { text } });
const col = (...ps: any[]) => ({ type: "column", content: ps });

function labDoc() {
  return { type: "doc", content: [
    p("chapter-heading", t("Styles lab")),
    p("lab-label", t("First-line indent (body style, the default)")),
    p("body", t("The harbour woke slowly that morning. Gulls worked the tide line, and the first boats stood out past the lamp rock while the water was still the colour of slate. Nobody on the quay spoke of the letter.")),
    p("body", t("Marta carried it anyway, folded twice inside her coat, where it seemed to weigh more than the coat did.")),
    p("lab-label", t("Drop cap (CSS ::first-letter), with notes and highlights")),
    p("dropcap", t("Every map is an argument about what matters. This one"), note("A footnote carries its own text. Hover the number, or see how it would print as an endnote."), t(" had been drawn by someone who cared more about wrecks than about harbours, and it showed. "), t("Highlighted text", hl("#fff2a8")), t(" can use any colour, and "), t("a second colour", hl("#cdeedd")), t(" sits beside it"), note("Second note: numbering follows reading order (a CSS counter).") , t(".")),
    p("lab-label", t("Left and right margins, as paragraph styles")),
    p("epigraph", t("\u201CThe sea keeps its own accounts.\u201D")),
    p("epigraph-by", t("\u2014 harbour saying")),
    p("blockquote", t("A block quotation is indented on both sides. It is a paragraph style, so changing the style changes every quotation in the book at once, with no edits to the text itself.")),
    p("lab-label", t("Borders (paragraph box and inline box)")),
    p("boxed", t("A boxed paragraph, for a letter, a sign or a telegram. A word can also carry its own "), t("inline border", { type: "box" }), t(".")),
    p("lab-label", t("Parallel text (two columns, each with its own paragraphs)")),
    { type: "parallel", content: [
      col(p("body", t("The tide turns at nine, and the boats go out with it.")), p("body", t("Nobody speaks of the letter."))),
      col(p("body", t("La marea cambia a las nueve y los barcos salen con ella.")), p("body", t("Nadie habla de la carta."))),
    ] },
    p("lab-label", t("Spelling (red wave) and grammar (blue double line) indicators, display only")),
    p("body", t("We will definately recieve teh answer tomorow, wich is why the the lanturn stays lit. They could of left sooner, but a owl was nesting in the loft.")),
    p("lab-label", t("Screenplay styles, with their own indents")),
    p("scene-heading", t("INT. LAMP ROOM - NIGHT")),
    p("action", t("Rain on the glass. MARTA winds the clockwork, counting under her breath.")),
    p("character", t("MARTA")),
    p("parenthetical", t("(not looking up)")),
    p("dialogue", t("If it stops, they will see us from the shore. Is that what you want?")),
    p("character", t("OSKAR")),
    p("dialogue", t("I want to know who the letter was for.")),
    p("transition", t("CUT TO:")),
  ] };
}

function openLab(row: HTMLElement) {
  document.querySelectorAll("#list .sel").forEach((e) => e.classList.remove("sel"));
  row.classList.add("sel");
  currentId = null;
  $("paper").className = "prose";
  showMessage(null);
  editor.commands.setContent(labDoc(), false);
  editor.setEditable(true);
  editor.view.dispatch(editor.state.tr.setMeta("rescan", true).setMeta("addToHistory", false));
  $("title").textContent = "Portmanteau \u00B7 Styles lab";
  $("status").textContent = "Demonstration only (not saved)";
  refresh();
}
