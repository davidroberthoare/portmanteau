// Database: + New item adds an item; tags are saved.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "database" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//button[text()='+ New item']")).waitForExist({ timeout: 15000 });
  const lis = () => b.execute(() => document.querySelector("ul").children.length);
  const before = await lis();
  await (await b.$("//button[text()='+ New item']")).click();
  await b.waitUntil(async () => (await lis()) === before + 1, { timeout: 8000 }).catch(() => {});
  check((await lis()) === before + 1, `an item was added (${before} -> ${await lis()})`);
  const tags = await b.$("input[aria-label='Tags']");
  await tags.waitForExist({ timeout: 5000 });
  const type = (text) => b.execute((e, v) => { e.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, v); e.dispatchEvent(new Event("input", { bubbles: true })); }, tags, text);
  await type("harbour,");
  await sleep(700);
  await type("sea");
  await b.keys("Enter");
  await sleep(1000);
  check(await b.execute(() => document.body.textContent.includes("#harbour")), "the tags show as chips");
  await b.saveScreenshot("../shots/tauri/database-item.png");
  await b.execute(() => { window.__a = null; window.__TAURI_INTERNALS__.invoke("execute", { command: "item.list", payload: {} }).then((r) => { window.__a = JSON.stringify(r.data); }); });
  await b.waitUntil(async () => (await b.execute(() => window.__a)) !== null, { timeout: 5000 });
  check((await b.execute(() => window.__a)).includes('"harbour","sea"'), "the tags were saved");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
