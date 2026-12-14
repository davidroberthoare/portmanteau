// Review aid: one screenshot of every page (not part of `npm run e2e`).
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const shot = (n) => resolve(here, `../../shots/tauri/r-${n}.png`);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => process.exit(1), 150000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "ignore" });
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.setWindowSize(1440, 930);
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await sleep(1500);
  const go = async (label) => { await b.execute((l) => [...document.querySelectorAll("nav button")].find((e) => e.textContent.trim() === l.replace("small-", ""))?.click(), label); await sleep(1500); await b.saveScreenshot(shot(label.toLowerCase())); };
  await b.setWindowSize(1000, 700);
  await sleep(800);
  await b.saveScreenshot(shot("small-write"));
  for (const v of ["Database", "Research", "Compile", "Corkboard", "Settings"]) await go("small-" + v).catch(() => {});
  await b.setWindowSize(1440, 930);
  await go("Settings");
  await b.execute(() => [...document.querySelectorAll("button")].find((e) => e.textContent.trim() === "Appearance")?.click());
  await sleep(800); await b.saveScreenshot(shot("appearance"));
  await b.deleteSession();
} finally { driver.kill(); }
