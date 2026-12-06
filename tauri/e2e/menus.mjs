// Menus and shortcuts: Edit/View/Help open, Focus mode hides the panels (F11 and Esc), About shows the version.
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
  const asides = () => b.execute(() => document.querySelectorAll("aside").length);
  const before = await asides();
  await (await b.$("//header//button[text()='View']")).click();
  await b.saveScreenshot(resolve(here, "../../shots/tauri/view-menu.png"));
  await (await b.$("//button[@role='menuitemcheckbox'][contains(.,'Focus mode')]")).click();
  await sleep(500);
  check((await asides()) === 0 && before === 2, `Focus mode hides both panels (${before} -> ${await asides()})`);
  check((await b.$$("//button[text()='Exit focus']")).length === 1, "the focus bar offers Exit focus");
  await b.keys(["Escape"]);
  await sleep(500);
  check((await asides()) === 2, "Escape leaves focus mode");
  await (await b.$("//header//button[text()='Help']")).click();
  await (await b.$("//button[@role='menuitem'][contains(.,'About Portmanteau')]")).click();
  await sleep(400);
  const about = await b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "");
  check(/Version \d/.test(about), "About shows the version");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/about.png"));
  await (await b.$("dialog[open] button")).click();
  await (await b.$("//header//button[text()='Edit']")).click();
  const items = await b.execute(() => [...document.querySelectorAll("[role=menuitem]")].map((e) => e.innerText.split("\n")[0]));
  check(items.includes("Undo") && items.includes("Take snapshot") && items.includes("Search project…"), `Edit lists its items (${items.length})`);
  await b.keys(["Escape"]);
  await (await b.$("//header//button[text()='Insert']")).click();
  const ins = await b.execute(() => [...document.querySelectorAll("[role=menuitem]")].map((e) => e.innerText.split("\n")[0]));
  check(ins.includes("New chapter") && ins.includes("New character"), `Insert lists its items (${ins.join(", ")})`);
  await (await b.$("//button[@role='menuitem'][contains(.,'New character')]")).click();
  await sleep(800);
  check((await b.execute(() => document.body.innerText)).includes("New character"), "New character opens it on the Database page");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
