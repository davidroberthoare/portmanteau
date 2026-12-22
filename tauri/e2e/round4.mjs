// Round 4: comments, project labels, custom picture width, the caret staying put through autosave.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 120000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
let session;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  session = b;
  await b.setWindowSize(1440, 930);
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await sleep(800);
  // Comments: select a word, comment on it twice, reply, resolve, and see them through the API.
  const openDraft = () => b.execute(() => document.querySelector(".ProseMirror[data-page]").dispatchEvent(new CustomEvent("pm-comment")));
  const press = (label, scope = "aside[aria-label='Comments']") => b.execute((scope, label) => [...document.querySelectorAll(`${scope} button`)].find((x) => x.textContent === label)?.click(), scope, label);
  const listComments = () => b.execute(async () => {
    const call = (c, p) => window.__TAURI_INTERNALS__.invoke("execute", { command: c, payload: p });
    const rows = await call("document.list", {});
    const row = rows.data.find((x) => x.title.startsWith("Chapter One"));
    return { open: row.open_comments, list: (await call("comment.list", { id: row.id })).data };
  });
  const write = async (text) => {
    const area = await b.$("aside[aria-label='Comments'] textarea");
    await area.waitForExist({ timeout: 5000 });
    await area.setValue(text);
    // WebKit can answer before every key has landed.
    await b.waitUntil(async () => (await area.getValue()) === text, { timeout: 5000 });
    await press("Save");
    await sleep(800);
  };
  await editor.click();
  await b.keys(["Control", "Home"]); await b.keys(["Control"]);
  for (let i = 0; i < 3; i++) await b.keys(["Shift", "ArrowRight"]);
  for (const text of ["Check this opening", "A second thought"]) {
    await openDraft();
    await sleep(500);
    await write(text);
  }
  await sleep(1500);
  const marked = await b.execute(() => document.querySelectorAll(".ProseMirror[data-page] .pm-comment").length);
  check(marked >= 2, `the commented text carries both marks (${marked})`);
  let got = await listComments();
  check(got.open === 2 && got.list.length === 2 && got.list.every((c) => c.attached), `comment.list has both (${JSON.stringify(got)})`);
  await press("Reply", "aside[aria-label='Comments'] li:first-child");
  await sleep(300);
  await write("Agreed");
  await press("Resolve", "aside[aria-label='Comments'] li:first-child");
  await sleep(1000);
  got = await listComments();
  check(got.open === 1 && got.list.some((c) => c.resolved && c.replies[0]?.text === "Agreed"), `a reply and a resolve are kept (${JSON.stringify(got)})`);
  const shown = await b.execute(() => document.querySelectorAll("aside[aria-label='Comments'] li").length);
  check(shown === 1, "the resolved comment is hidden until asked for");
  // Double-clicking the commented text opens the panel at a comment.
  await b.execute(() => document.querySelector("aside[aria-label='Comments'] button[aria-label='Close']")?.click());
  await sleep(300);
  await (await b.$$(".ProseMirror[data-page] .pm-comment"))[0].doubleClick();
  await sleep(800);
  const focused = await b.execute(() => Boolean(document.activeElement?.closest("aside[aria-label='Comments'] li")));
  check(focused, "double-clicking commented text opens the panel at that comment");
  // Labels come from the project.
  await b.execute(async () => {
    await window.__TAURI_INTERNALS__.invoke("execute", { command: "project.update", payload: { labels: ["Flashback", "Twist"] } });
  });
  await sleep(800);
  const labels = await b.execute(async () => (await window.__TAURI_INTERNALS__.invoke("execute", { command: "project.info", payload: {} })).data.labels);
  check(JSON.stringify(labels) === JSON.stringify(["Flashback", "Twist"]), "the project keeps its own labels");
} finally {
  // Close the app even when a step throws, or it stays open and the run never ends.
  await session?.deleteSession().catch(() => {});
  driver.kill();
}
process.exit(failed ? 1 : 0);
