// Import with review: open the dialog from File, read a Fountain file, rename one document, add, and see it in the binder.
import { spawn } from "node:child_process";
import { writeFileSync, mkdirSync } from "node:fs";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const dir = "/tmp/claude-1000/import-in";
mkdirSync(dir, { recursive: true });
const file = `${dir}/short.fountain`;
writeFileSync(file, "Title: Tiny Play\nAuthor: Test Writer\n\nINT. KITCHEN - DAY\n\nMARA stands at the window.\n\nMARA\nThe tide is out.\n\nEXT. HARBOUR - NIGHT\n\nA lamp burns.\n");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 80000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  const rows = () => b.execute(() => document.querySelectorAll("[role=treeitem]").length);
  const before = await rows();
  await (await b.$("//button[text()='File']")).click();
  await b.saveScreenshot(resolve(here, "../../shots/tauri/file-menu.png"));
  await (await b.$("//button[@role='menuitem'][starts-with(.,'Import')]")).click();
  const path = await b.$("dialog[open] input[aria-label=File]");
  await path.setValue(file);
  await b.execute(() => document.activeElement?.blur());
  await b.waitUntil(async () => (await b.$$("dialog[open] ul li")).length > 0, { timeout: 15000 });
  const text = await b.execute(() => document.querySelector("dialog[open]").innerText);
  check(text.includes("Fountain"), "the file is read as Fountain");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/import.png"));
  const title = (await b.$$("dialog[open] ul li input[aria-label=Title]"))[0];
  await title.setValue("Imported Kitchen Scene");
  await sleep(400);
  await (await b.$("//dialog[@open]//button[starts-with(.,'Add ')]")).click();
  await sleep(1500);
  check((await rows()) > before, `documents were added to the binder (${before} -> ${await rows()})`);
  const titles = await b.execute(() => [...document.querySelectorAll("[role=treeitem]")].map((e) => e.innerText));
  check(titles.some((t) => t.includes("Imported Kitchen Scene")), "the renamed title appears");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
