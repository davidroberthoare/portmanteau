// Highlight: select text, press the H button, the marker shows, survives leaving and coming back,
// and the Paged view paints it too.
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
  const page = await b.$(".ProseMirror[data-page]");
  await page.waitForExist({ timeout: 15000 });
  await page.click();
  await b.keys(["Control", "a"]);
  await b.keys(["Control", "Shift", "h"]);
  await sleep(500);
  check((await b.$$(".ProseMirror[data-page] mark.pm-highlight")).length > 0, "Ctrl+Shift+H highlights the selection");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/highlight.png"));
  await page.click();
  await b.keys(["Control", "a"]);
  await b.keys(["Control", "Shift", "h"]);
  await sleep(300);
  check((await b.$$(".ProseMirror[data-page] mark.pm-highlight")).length === 0, "pressing it again removes the highlight");
  await page.click();
  await b.keys(["Control", "a"]);
  await (await b.$("//button[@title='Highlight (Ctrl/Cmd+Shift+H)']")).click();
  await sleep(500);
  check((await b.$$(".ProseMirror[data-page] mark.pm-highlight")).length > 0, "the toolbar H button highlights too");
  await page.click();
  await b.keys(["Control", "a"]);
  await (await b.$("//button[@title='Box around the text']")).click();
  await sleep(500);
  check((await b.$$(".ProseMirror[data-page] span.pm-border")).length > 0, "the box button draws a border round the selection");
  await b.execute(() => document.activeElement && document.activeElement.blur());
  await sleep(1500);
  // Leave the document and come back: the mark was saved.
  await (await b.$("//aside//*[contains(text(),'Chapter Two')]")).click();
  await sleep(1200);
  await (await b.$("//aside//*[contains(text(),'Chapter One')]")).click();
  await sleep(1200);
  check((await b.$$(".ProseMirror[data-page] mark.pm-highlight")).length > 0, "the highlight is still there after reopening the document");
  check((await b.$$(".ProseMirror[data-page] span.pm-border")).length > 0, "the border is still there after reopening the document");
  await (await b.$("//header//button[text()='Paged']")).click();
  await sleep(1500);
  const painted = await b.execute(() => [...document.querySelectorAll("svg tspan")].filter((t) => t.getAttribute("stroke") === "#ffeb78").length);
  check(painted > 0, `the Paged view paints it (${painted} runs)`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/highlight-paged.png"));
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
