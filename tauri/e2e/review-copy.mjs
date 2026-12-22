// Sharing with a reader: the Share dialog, and (later) the reader's view of the copy.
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
  const name = await b.$("dialog[open] input:not([type=checkbox])");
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
} finally {
  await session?.deleteSession().catch(() => {});
  driver.kill();
}
process.exit(failed ? 1 : 0);
