// Typing and saving must not reload the field from outside (that is what moved the caret).
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 90000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.setWindowSize(1440, 930);
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await sleep(1000);
  await editor.click();
  await b.keys(["Control", "End"]); await b.keys(["Control"]);
  await b.execute(() => { window.__reloads = 0; });
  for (const word of ["alpha ", "beta ", "gamma "]) { await b.keys(word.split("")); await sleep(900); }
  await sleep(4000);
  const n = await b.execute(() => window.__reloads ?? 0);

  check(n === 0, `typing and autosave caused no reload of the editor (${n})`);
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
