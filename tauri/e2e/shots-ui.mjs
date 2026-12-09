// Screenshots of the screens for looking at by eye (not part of `npm run e2e`).
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const shot = (name) => resolve(here, `../../shots/tauri/${name}.png`);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => process.exit(1), 120000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: process.env.DOC ?? "Chapter One" }, stdio: "inherit" });
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.setWindowSize(1440, 930);
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await sleep(2500);
  await b.saveScreenshot(shot("ui-write"));
  const js = (f, ...a) => b.execute(f, ...a);
  const click = (text) => js((t) => [...document.querySelectorAll("button")].find((e) => e.textContent.trim().startsWith(t) || e.getAttribute("aria-label") === t)?.click(), text);
  await click("Spelling and grammar"); await sleep(800); await b.saveScreenshot(shot("ui-checks")); await click("Spelling and grammar");
  await click("Focus"); await sleep(600); await b.saveScreenshot(shot("ui-focus")); await click("Exit focus");
  const go = async (label, name) => { await js((l) => [...document.querySelectorAll("nav button")].find((e) => e.textContent.trim() === l)?.click(), label); await sleep(1800); await b.saveScreenshot(shot(name)); };
  await go("Compile", "ui-compile");
  await go("Versions", "ui-versions");
  await go("Database", "ui-database");
  await js(() => document.querySelector("ul li button")?.click()); await sleep(800); await b.saveScreenshot(shot("ui-database-item"));
  await go("Research", "ui-research");
  await js(() => document.querySelector("ul li button")?.click()); await sleep(1200); await b.saveScreenshot(shot("ui-research-note"));
  await click("Show Editor"); await sleep(1200); await b.saveScreenshot(shot("ui-research-editor")); await click("Hide Editor");
  await go("Settings", "ui-settings");
  await click("Styles"); await sleep(1200); await b.saveScreenshot(shot("ui-styles"));
  await b.deleteSession();
} finally { driver.kill(); }
