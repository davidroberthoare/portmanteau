// Review aid: exploratory interactions with real pointer events; prints findings.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const shot = (n) => resolve(here, `../../shots/tauri/p-${n}.png`);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => process.exit(1), 170000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "ignore" });
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.setWindowSize(1440, 930);
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await sleep(1500);
  await b.execute(() => { window.__errs = []; window.__ctx = []; addEventListener("error", (e) => __errs.push(e.message)); addEventListener("unhandledrejection", (e) => __errs.push(String(e.reason))); document.addEventListener("contextmenu", (e) => setTimeout(() => __ctx.push(`${e.target.tagName}.${e.target.className?.toString().slice(0,20)}:${e.defaultPrevented}`), 0)); });
  const rc = async (el) => { await b.action("pointer").move({ origin: el }).down({ button: 2 }).up({ button: 2 }).perform(); await sleep(500); };
  // right-click: binder row, editor text, top bar, inspector
  const row = await b.$("[role=treeitem]:nth-child(3)");
  await rc(row); await b.saveScreenshot(shot("ctx-binder"));
  await b.keys(["Escape"]);
  const para = await b.$(".ProseMirror p:nth-child(3)");
  await rc(para); await b.saveScreenshot(shot("ctx-editor"));
  await b.keys(["Escape"]);
  await rc(await b.$("footer")); await rc(await b.$("aside:last-of-type")); await rc(await b.$("header"));
  console.log("contextmenu defaultPrevented:", await b.execute(() => __ctx));
  console.log("contextmenu after:", await b.execute(() => __ctx));
  await rc(para); await b.saveScreenshot(shot("ctx-editor2"));
  console.log("menu items:", await b.execute(() => [...document.querySelectorAll("[role=menu] [role=menuitem]")].map((e) => e.textContent)));
  await b.keys(["Escape"]); await sleep(300);
  console.log("menu closed:", await b.execute(() => !document.querySelector("[role=menu]")));
  // select a word by double click -> mini toolbar
  await b.action("pointer").move({ origin: para, x: 40, y: 0 }).down().up().down().up().perform(); await sleep(600);
  await b.saveScreenshot(shot("dblclick"));
  console.log("errors:", await b.execute(() => __errs));
  await b.deleteSession();
} finally { driver.kill(); }
