// Project page: a detail typed there reaches the project.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "project" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//label[contains(.,'Author')]//input")).waitForExist({ timeout: 15000 });
  await sleep(1000);
  // Select and type over, as a person would. setValue clears first, which can save an empty
  // name and redraw the field while the letters are still arriving.
  const author = await b.$("//label[contains(.,'Author')]//input");
  await author.click();
  await b.execute(() => document.activeElement.select());
  await b.keys("Ada Marlowe".split(""));
  await b.waitUntil(async () => (await author.getValue()) === "Ada Marlowe", { timeout: 5000 });
  await b.execute(() => document.activeElement.blur());
  await sleep(800);
  await b.saveScreenshot("../shots/tauri/project.png");
  await b.execute(() => { window.__a = null; window.__TAURI_INTERNALS__.invoke("execute", { command: "project.info", payload: {} }).then((r) => { window.__a = JSON.stringify(r.data); }); });
  await b.waitUntil(async () => (await b.execute(() => window.__a)) !== null, { timeout: 5000 });
  check((await b.execute(() => window.__a)).includes("Ada Marlowe"), "the author was saved");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
