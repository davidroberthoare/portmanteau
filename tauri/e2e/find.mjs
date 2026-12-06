// Find bar: Ctrl+F marks matches, Ctrl+H replaces them all, and the change is saved.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await editor.click();
  await b.keys(["Control", "End"]);
  await b.keys(" zebra and zebra.");
  await sleep(1000);
  await b.keys(["Control", "h"]);
  const find = await b.$('input[aria-label="Find"]');
  await find.waitForExist({ timeout: 5000 });
  await find.setValue("zebra");
  await sleep(1200);
  const n = await b.execute(() => document.querySelectorAll(".pm-find").length);
  check(n === 2, `two matches are marked (${n})`);
  await (await b.$('input[aria-label="Replace with"]')).setValue("okapi");
  await (await b.$("//button[text()='Replace all']")).click();
  await sleep(2000);
  const text = await b.execute(() => document.querySelector(".ProseMirror[data-page]").textContent);
  check(text.includes("okapi and okapi.") && !text.includes("zebra"), "both were replaced in the editor");
  await b.execute(() => {
    window.__answer = null;
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("document.list", {}).then((rows) => call("document.get", { id: rows.data.find((r) => r.title.startsWith("Chapter One")).id })).then((d) => { window.__answer = JSON.stringify(d.data.content); });
  });
  await b.waitUntil(async () => (await b.execute(() => window.__answer)) !== null, { timeout: 10000 });
  check((await b.execute(() => window.__answer)).includes("okapi and okapi."), "the replacement was saved");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
