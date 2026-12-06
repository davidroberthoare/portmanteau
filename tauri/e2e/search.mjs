// Search: results are listed and clicking one selects the match in the editor.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "search" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$('input[aria-label="Find"]')).waitForExist({ timeout: 15000 });
  const box = await b.$('input[aria-label="Find"]');
  await box.waitForExist({ timeout: 5000 });
  await box.setValue("harbour");
  await sleep(1500);
  const places = await b.execute(() => document.querySelectorAll("ul li").length);
  check(places > 0, `results are listed (${places})`);
  await b.saveScreenshot("../shots/tauri/search.png");
  await b.execute(() => document.querySelector("ul li button").click());
  await sleep(1500);
  const sel = await b.execute(() => window.getSelection().toString());
  check(sel.toLowerCase() === "harbour", `the match is selected in the editor (${JSON.stringify(sel)})`);
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
