// Paged view in Write: pages show, and clicking a line goes back to Continuous with the caret there.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 80000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await (await b.$("//header//button[text()='Paged']")).click();
  await b.waitUntil(async () => (await b.$$("svg[role=img]")).length > 0, { timeout: 20000 });
  const editor = await b.execute(() => document.querySelectorAll(".ProseMirror[data-page]").length);
  check(editor === 0, "the editor is replaced by pages");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/paged-write.png"));
  const lines = await b.$$("svg[role=img] text");
  check(lines.length > 3, `pages carry text (${lines.length} lines)`);
  await b.execute(() => document.querySelector("svg[role=img] text[style*=cursor]").dispatchEvent(new MouseEvent("click", { bubbles: true })));
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 8000 });
  check(true, "a click on a line returns to the editor");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
