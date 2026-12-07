// Research: + New note adds a note to the list and opens it in the editor; Source is saved.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "research" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//button[text()='+ New note']")).waitForExist({ timeout: 15000 });
  const lis = () => b.execute(() => document.querySelectorAll("ul li button").length);
  const before = await lis();
  await (await b.$("//button[text()='+ New note']")).click();
  await sleep(1200);
  check((await lis()) === before + 1, `a note was added (${before} -> ${await lis()})`);
  check(await (await b.$(".ProseMirror[data-page]")).isExisting(), "the note opens in the editor");
  await b.execute(() => { const i = [...document.querySelectorAll("label")].find((l) => l.textContent.startsWith("Source")).querySelector("input"); i.focus(); });
  await b.keys("Hansard");
  await b.execute(() => document.activeElement.blur());
  await sleep(800);
  await b.execute(() => { window.__a = null; window.__TAURI_INTERNALS__.invoke("execute", { command: "research.list", payload: {} }).then((r) => { window.__a = JSON.stringify(r.data); }); });
  await b.waitUntil(async () => (await b.execute(() => window.__a)) !== null, { timeout: 5000 });
  check((await b.execute(() => window.__a)).includes("Hansard"), "the source was saved");
  await (await b.$("//label[contains(.,'Kind')]//select")).selectByAttribute("value", "Interview");
  await sleep(800);
  check(await b.execute(() => [...document.querySelectorAll("label")].some((l) => l.textContent.startsWith("Who, and when"))), "the Source label follows the kind (Interview: Who, and when)");
  check(await (await b.$("//button[text()='Paste clipping']")).isExisting(), "Paste clipping is offered");
  await (await b.$("//strong[text()='Mentioned in']")).waitForExist({ timeout: 5000 });
  check(await b.execute(() => document.body.innerText.includes("Nowhere yet")), "Mentioned in lists where a note is linked (nowhere yet)");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
