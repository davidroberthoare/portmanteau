// `npm run e2e:script`: in a screenplay, Tab cycles the style, Ctrl+3 picks a cue, typing in
// the cue opens the name popup and Enter accepts a name and moves on to dialogue.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 60000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Cold Harbor" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await editor.click();
  await b.keys(["Control", "End"]);
  await b.keys("Enter");
  const last = () => b.execute(() => document.querySelector(".ProseMirror[data-page]").lastElementChild.getAttribute("data-style"));
  const before = await last();
  await b.keys("Tab");
  const after = await last();
  check(before !== after, `Tab changed the style (${before} -> ${after})`);
  await b.keys(["Control", "3"]);
  check((await last()) === "character", "Ctrl+3 made a character cue");
  await b.keys("Ma");
  await sleep(300);
  const popup = await b.execute(() => document.querySelector("[role=listbox]")?.textContent ?? "");
  check(popup.length > 0, `the name popup opened (${popup.slice(0, 40)})`);
  await b.keys("Enter");
  await sleep(300);
  check((await last()) === "dialogue", "Enter accepted a name and moved on to dialogue");
  const gone = await b.execute(() => !document.querySelector("[role=listbox]"));
  check(gone, "the popup closed");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
