// Crash recovery: unsaved typing is copied aside; after the app is killed, the next start offers it back.
import { spawn } from "node:child_process";
import { rmSync, mkdirSync, readdirSync } from "node:fs";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const xdg = "/tmp/claude-1000/xdg-recovery";
rmSync(xdg, { recursive: true, force: true });
mkdirSync(xdg, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 100000).unref();
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
const launch = async (extra) => {
  const driver = spawn("tauri-driver", [], { env: { ...process.env, XDG_CONFIG_HOME: xdg, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One", ...extra }, stdio: "inherit" });
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  return { driver, b };
};
try {
  // First run: type, let it autosave into the workspace, ask for the safety copy, then die.
  let { driver, b } = await launch({});
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await editor.click();
  await b.keys(["Control", "End"]);
  await b.keys(["Control"]);
  await b.keys(" ZEBRARECOVERY".split(""));
  await sleep(2500);
  await b.execute(() => { void window.__TAURI_INTERNALS__.invoke("recovery_keep"); });
  await sleep(1500);
  check(readdirSync(`${xdg}/portmanteau/recovery`).some((f) => f.endsWith(".zip")), "a safety copy was written");
  await b.deleteSession();
  driver.kill();
  await sleep(1500);

  // Second run: the question appears; bring the work back.
  ({ driver, b } = await launch({ PORTMANTEAU_RECOVERY: "1" }));
  await (await b.$("dialog[open]")).waitForExist({ timeout: 15000 });
  const text = await b.execute(() => document.querySelector("dialog[open]").innerText);
  check(text.includes("Unsaved work found"), "the next start offers the safety copy");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/recovery.png"));
  await (await b.$("//dialog[@open]//button[text()='Bring it back']")).click();
  await sleep(1500);
  const body = await b.execute(() => document.querySelector(".ProseMirror[data-page]")?.innerText ?? "");
  check(body.includes("ZEBRARECOVERY"), "the typed text is back");
  check(!readdirSync(`${xdg}/portmanteau/recovery`).some((f) => f.endsWith(".zip")), "the copy is removed after it is brought back");
  await b.deleteSession();
  driver.kill();
} catch (e) { console.error(e); failed = true; }
process.exit(failed ? 1 : 0);
