// Split view in Write (second editor with its own document) and the editor kept beside another page.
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
  const pane = "aside[aria-label='Split view']";
  await (await b.$("//header//button[text()='Split view']")).click();
  await sleep(1200);
  check((await b.$$(pane)).length === 1, "Split view opens a second pane");
  const pages = await b.execute((p) => document.querySelectorAll(`${p} svg`).length, pane);
  check(pages > 0, "with the same document it shows read-only pages");
  const options = await b.execute((p) => [...document.querySelectorAll(`${p} option`)].map((o) => ({ v: o.value, t: o.textContent })), pane);
  const other = options.find((o) => o.v && o.t.includes("Chapter Two"));
  await (await b.$(`${pane} select`)).selectByAttribute("value", other.v);
  await sleep(1200);
  const editors = await b.execute((p) => document.querySelectorAll(`${p} .ProseMirror`).length, pane);
  check(editors >= 1, `another document opens in a second editor (${other.t})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/split.png"));
  // Drag the handle between the two pages: the second page gets wider.
  const widthOf = () => b.execute((p) => document.querySelector(p).getBoundingClientRect().width, pane);
  const drag = (by) => b.execute((p, by) => {
    const grip = document.querySelector(p).previousElementSibling;
    const x = grip.getBoundingClientRect().x;
    grip.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, clientX: x }));
    window.dispatchEvent(new PointerEvent("pointermove", { clientX: x + by }));
    window.dispatchEvent(new PointerEvent("pointerup", {}));
  }, pane, by);
  // Narrow it first: the width is remembered between runs and may already be at its limit.
  await drag(3000);
  await sleep(300);
  const w0 = await widthOf();
  await drag(-120);
  await sleep(500);
  const w1 = await widthOf();
  check(Math.abs(w1 - w0 - 120) < 3, `dragging the split handle widens the second page (${Math.round(w0)} -> ${Math.round(w1)})`);
  await (await b.$("//header//button[text()='Close split view']")).click();
  await sleep(400);
  check((await b.$$(pane)).length === 0, "Close split view removes it");
  await (await b.$("//header//button[text()='View']")).click();
  await (await b.$("//button[@role='menuitem'][contains(.,'Outline')]")).click();
  await sleep(500);
  await (await b.$("//header//button[text()='Show Editor']")).click();
  await sleep(1200);
  check((await b.$$("aside[aria-label='Editor'] .ProseMirror")).length === 1, "Show Editor keeps the writing page beside another page");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/pinned.png"));
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
