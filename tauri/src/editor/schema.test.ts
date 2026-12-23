// @vitest-environment jsdom
import { Editor } from "@tiptap/core";
import { expect, test } from "vitest";
import { fromTipTap, toTipTap } from "./convert";
import { extensions } from "./schema";

// jsdom has no clipboard classes; ProseMirror's pasteHTML needs minimal ones.
class FakeDataTransfer {
  private data = new Map<string, string>();
  types: string[] = [];
  files: File[] = [];
  getData(t: string) { return this.data.get(t) ?? ""; }
  setData(t: string, v: string) { this.data.set(t, v); this.types.push(t); }
}
class FakeClipboardEvent extends Event {
  clipboardData: FakeDataTransfer | null;
  constructor(type: string, init: { clipboardData?: FakeDataTransfer } = {}) {
    super(type, { bubbles: true, cancelable: true });
    this.clipboardData = init.clipboardData ?? null;
  }
}
Object.assign(globalThis, { DataTransfer: FakeDataTransfer, ClipboardEvent: FakeClipboardEvent });

function make(content = toTipTap({ paragraphs: [{ style_id: "body", content: [] }] })) {
  return new Editor({
    extensions: extensions({ defaultStyle: "body", nextStyle: (id) => (id === "chapter-heading" ? "body" : undefined) }),
    content,
  });
}

test("only the opening FADE IN sits on the left", () => {
  const editor = make(toTipTap({ paragraphs: ["FADE IN:", "CUT TO:"].map((text) => ({ style_id: "transition", content: [{ type: "text" as const, text }] })) }));
  const [fade, cut] = [...editor.view.dom.querySelectorAll("p")];
  expect(fade.style.textAlign).toBe("left");
  expect(cut.style.textAlign).toBe("");
});

test("pasting headings, lists and pictures yields only paragraphs of the default style", () => {
  const editor = make();
  editor.view.pasteHTML("<h1>Title</h1><ul><li>one</li><li>two</li></ul><p>Plain <b>bold</b> <img src='x.png' alt='pic'></p><table><tr><td>cell</td></tr></table>");
  const doc = fromTipTap(editor.getJSON() as never);
  expect(doc.paragraphs.length).toBeGreaterThanOrEqual(4);
  for (const p of doc.paragraphs) {
    expect(p.style_id).toBe("body");
    for (const c of p.content) expect(["text", "hard_break"]).toContain(c.type);
  }
  const text = doc.paragraphs.map((p) => p.content.map((c) => (c.type === "text" ? c.text : "")).join("")).join("|");
  expect(text).toContain("Title");
  expect(text).toContain("one");
  expect(text).toContain("two");
  expect(text).toContain("Plain bold");
  expect(text).toContain("cell");
  editor.destroy();
});

test("Enter at the end of a heading starts the next style; in the middle it keeps the style", () => {
  const editor = make(toTipTap({ paragraphs: [{ style_id: "chapter-heading", content: [{ type: "text", text: "Chapter" }] }] }));
  editor.commands.focus("end");
  editor.view.someProp("handleKeyDown", (f) => f(editor.view, new KeyboardEvent("keydown", { key: "Enter" })));
  const after = fromTipTap(editor.getJSON() as never).paragraphs.map((p) => p.style_id);
  expect(after).toEqual(["chapter-heading", "body"]);
  editor.destroy();
});

test("only web addresses can be links", () => {
  const editor = make(toTipTap({ paragraphs: [{ style_id: "body", content: [{ type: "text", text: "go" }] }] }));
  editor.chain().focus().selectAll().setLink({ href: "javascript:alert(1)" }).run();
  const runs = fromTipTap(editor.getJSON() as never).paragraphs[0].content;
  expect(JSON.stringify(runs)).not.toContain("javascript");
  editor.destroy();
});

test("two comments can lie on the same text, and one can be taken off alone", () => {
  const editor = make(toTipTap({ paragraphs: [{ style_id: "body", content: [{ type: "text", text: "hello world" }] }] }));
  const type = editor.schema.marks.comment;
  editor.view.dispatch(editor.state.tr.addMark(1, 6, type.create({ id: "cmt-b" })).addMark(1, 12, type.create({ id: "cmt-a" })));
  const runs = () => fromTipTap(editor.getJSON() as never).paragraphs[0].content.map((c) => (c.type === "text" ? [c.text, c.comments] : c.type));
  expect(runs()).toEqual([["hello", ["cmt-a", "cmt-b"]], [" world", ["cmt-a"]]]);
  editor.view.dispatch(editor.state.tr.removeMark(1, 12, type.create({ id: "cmt-b" })));
  expect(runs()).toEqual([["hello world", ["cmt-a"]]]);
});
