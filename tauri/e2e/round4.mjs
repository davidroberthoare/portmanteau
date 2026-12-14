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
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.setWindowSize(1440, 930);
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await sleep(800);
  // Comments: select a word, add a comment, write it in the panel, see it listed through the API.
  await editor.click();
  await b.keys(["Control", "Home"]); await b.keys(["Control"]);
  await b.keys(["Shift", "ArrowRight", "ArrowRight", "ArrowRight"]); await b.keys(["Shift"]);
  await b.execute(() => document.querySelector(".ProseMirror[data-page]").dispatchEvent(new CustomEvent("pm-comment")));
  await sleep(500);
  const area = await b.$("aside[aria-label='Comments'] textarea");
  check(await area.isExisting(), "the comments panel opened with a new comment");
  await area.setValue("Check this opening");
  await sleep(1500);
  const marked = await b.execute(() => document.querySelectorAll(".ProseMirror[data-page] .pm-comment").length);
  check(marked >= 1, "the commented text is marked in the editor");
  const listed = await b.execute(async () => {
    const call = (c, p) => window.__TAURI_INTERNALS__.invoke("execute", { command: c, payload: p });
    const rows = await call("document.list", {});
    const id = rows.data.find((x) => x.title.startsWith("Chapter One")).id;
    return (await call("comment.list", { id })).data;
  });
  check(listed.length === 1 && listed[0].comment === "Check this opening", `comment.list returns it (${JSON.stringify(listed)})`);
  // Double-clicking the commented text opens the panel with the comment focused.
  await b.execute(() => document.querySelector("aside[aria-label='Comments'] button[aria-label='Close']")?.click());
  await sleep(300);
  await (await b.$(".ProseMirror[data-page] .pm-comment")).doubleClick();
  await sleep(600);
  const focused = await b.execute(() => document.activeElement?.closest("aside[aria-label='Comments']") !== null && document.activeElement?.tagName === "TEXTAREA");
  check(focused, "double-clicking a comment opens the panel and focuses its text");
  // Labels come from the project.
  await b.execute(async () => {
    await window.__TAURI_INTERNALS__.invoke("execute", { command: "project.update", payload: { labels: ["Flashback", "Twist"] } });
  });
  await sleep(800);
  const labels = await b.execute(async () => (await window.__TAURI_INTERNALS__.invoke("execute", { command: "project.info", payload: {} })).data.labels);
  check(JSON.stringify(labels) === JSON.stringify(["Flashback", "Twist"]), "the project keeps its own labels");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
