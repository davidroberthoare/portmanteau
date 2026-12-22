// Sharing with a reader: the Share dialog, then the reader's view of the copy.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { mkdirSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const shots = resolve(here, "../../shots/tauri");
mkdirSync(shots, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 120000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
// A fresh folder each run, inside the ignored screenshot folder.
const work = resolve(shots, `review-work-${Date.now()}`);
mkdirSync(work, { recursive: true });
let session;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  session = b;
  await b.setWindowSize(1440, 930);
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await sleep(800);
  const click = async (text) => {
    await b.execute((t) => [...document.querySelectorAll("button")].find((x) => x.textContent.trim().startsWith(t))?.click(), text);
    await sleep(400);
  };
  await click("File");
  await click("Share with someone");
  const name = await b.$("dialog[open] input:not([type=checkbox]):not([type=radio])");
  await name.waitForExist({ timeout: 5000 });
  await name.setValue("Sam");
  await b.waitUntil(async () => (await name.getValue()) === "Sam", { timeout: 5000 });
  await sleep(300);
  const state = await b.execute(() => {
    const d = document.querySelector("dialog[open]");
    const boxes = [...d.querySelectorAll("fieldset label")].map((l) => ({ name: l.textContent, on: l.querySelector("input").checked }));
    return { boxes, ready: !d.querySelector("button[type=submit]").disabled };
  });
  check(state.boxes.some((x) => x.name.startsWith("Chapter One") && x.on), "the book's chapters are ticked to start with");
  check(!state.boxes.some((x) => x.name === "Research"), "research is not offered");
  check(state.ready, "with a name, the file can be saved");
  await b.saveScreenshot(resolve(shots, "share.png"));
  // The guide opens over the Share window.
  await click("How sharing works");
  check(await b.execute(() => [...document.querySelectorAll("dialog[open] details")].some((d) => d.open && d.textContent.includes("Share with someone"))), "the guide opens at sharing");
  await b.saveScreenshot(resolve(shots, "share-help.png"));
  await b.execute(() => [...document.querySelectorAll("dialog[open]")].find((d) => d.querySelector("details")).close());
  await sleep(400);
  // The whole project offers to leave attached files out.
  await b.execute(() => document.querySelectorAll("dialog[open] input[name=can]")[1].click());
  await sleep(300);
  await b.execute(() => document.querySelectorAll("dialog[open] input[name=what]")[1].click());
  await sleep(300);
  check(await b.execute(() => document.querySelector("dialog[open]").textContent.includes("Include research attachments")), "the whole project has the attachments box");
  await b.saveScreenshot(resolve(shots, "share-whole.png"));
  await click("Cancel");

  // Make a copy and open it, as the reader would.
  const call = (command, payload) => b.execute(async (c, p) => window.__TAURI_INTERNALS__.invoke("execute", { command: c, payload: p }), command, payload);
  const chapter = (await call("document.list", {})).data.find((r) => r.title.startsWith("Chapter One"));
  const made = await call("review.create", { reader: "Sam", message: "Does the opening work?", documents: [chapter.id], path: resolve(work, "copy.zip") });
  check(made.ok, `the copy is written (${made.message})`);
  const opened = await call("project.open_zip", { path: resolve(work, "copy.zip"), folder: resolve(work, "copy.portmanteau") });
  check(opened.ok, `the copy opens (${opened.message})`);
  await (await b.$(".ProseMirror[contenteditable=false]")).waitForExist({ timeout: 15000 });
  await sleep(1500);
  const view = await b.execute(() => ({
    text: document.body.textContent,
    panel: Boolean(document.querySelector("aside[aria-label='Comments']")),
  }));
  check(view.panel && view.text.includes("Copy for Sam") && view.text.includes("Does the opening work?"), "the reader's view shows who it is for, the message and the comments panel");
  check(!view.text.includes("New document") && !view.text.includes("Compile") && !view.text.includes("Chapter Two"), "nothing else is offered");

  // Select with the mouse, comment with the button.
  await (await b.$$(".ProseMirror p"))[1].doubleClick();
  await sleep(500);
  const picked = await b.execute(() => window.getSelection().toString());
  check(picked.trim().length > 0, `double-click selects a word (${JSON.stringify(picked)})`);
  await click("Comment");
  const area = await b.$("aside[aria-label='Comments'] textarea");
  await area.waitForExist({ timeout: 5000 });
  await area.setValue("Nice word");
  await b.waitUntil(async () => (await area.getValue()) === "Nice word", { timeout: 5000 });
  await click("Save");
  await sleep(1200);
  const listed = (await call("comment.list", { id: chapter.id })).data;
  check(listed.length === 1 && listed[0].text === "Nice word" && listed[0].passage.trim() === picked.trim(), `the comment is on the selected word (${JSON.stringify(listed.map((c) => c.passage))})`);

  const buttons = await b.execute(() => [...document.querySelectorAll("aside[aria-label='Comments'] li button")].map((x) => x.textContent));
  check(!buttons.includes("Resolve") && buttons.includes("Delete") && buttons.includes("Reply"), `a reader can reply and remove their own, not resolve (${buttons.join(", ")})`);

  // Select with the keyboard, comment with the shortcut; typing changes nothing.
  await (await b.$$(".ProseMirror p"))[0].click();
  for (let i = 0; i < 4; i++) await b.keys(["Shift", "ArrowRight"]);
  await b.keys(["Control", "Alt", "m"]); await b.keys(["Control"]); await b.keys(["Alt"]);
  await sleep(600);
  check(await b.execute(() => Boolean(document.querySelector("aside[aria-label='Comments'] textarea"))), "the shortcut starts a comment on a keyboard selection");
  await click("Cancel");
  const before = await b.execute(() => document.querySelector(".ProseMirror").textContent);
  await (await b.$$(".ProseMirror p"))[0].click();
  await b.keys("zzz");
  await sleep(1000);
  check((await b.execute(() => document.querySelector(".ProseMirror").textContent)) === before, "typing does not change the text");
  const saved = (await call("project.info", {})).data;
  check(saved.dirty === false, "the comment was saved without being asked");
  await b.saveScreenshot(resolve(shots, "review-reader.png"));

  // Leaving the copy brings back the full interface. With nothing left unsent there is no question.
  await call("comment.delete", { id: chapter.id, comment: listed[0].id });
  await sleep(1500);
  await click("Finished commenting");
  await sleep(1500);
  check(await b.execute(() => document.body.textContent.includes("Compile") && !document.body.textContent.includes("Copy for Sam")), "finishing returns to the full interface");
} finally {
  await session?.deleteSession().catch(() => {});
  driver.kill();
}
process.exit(failed ? 1 : 0);
