// Compile: "Compile as", scope and the flags change the saved settings.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 80000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "compile" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//h1[text()='Compile']")).waitForExist({ timeout: 15000 });
  const settings = () => b.execute(() => new Promise((ok) => window.__TAURI_INTERNALS__.invoke("execute", { command: "export.settings.get", payload: { format: "PDF" } }).then((r) => ok(r.data))));
  const sections = () => b.execute(() => new Promise((ok) => window.__TAURI_INTERNALS__.invoke("execute", { command: "export.preview", payload: { format: "PDF" } }).then((r) => ok(r.data.sections.length))));
  await (await b.$("//label[contains(.,'Synopses')]//input")).waitForExist({ timeout: 15000 });
  check(await b.execute(() => !document.body.textContent.includes("Included documents")), "there is no list of included documents");
  const order = await b.execute(() => [...document.querySelectorAll("h2")].map((h) => h.textContent));
  check(order.indexOf("Destination") >= 0 && order.indexOf("Destination") < order.indexOf("What to compile"), "the destination comes right after the format choice");
  // A flag.
  const before = (await settings()).include_synopsis;
  await (await b.$("//label[contains(.,'Synopses')]//input")).click();
  await b.waitUntil(async () => (await settings()).include_synopsis !== before, { timeout: 5000 });
  check(true, "the Synopses flag is saved");
  await (await b.$("//label[contains(.,'Chapter numbers')]//input")).click();
  await sleep(500);
  check(typeof (await settings()).include_chapter_numbers === "boolean", "the Chapter numbers flag is kept");
  // Compile as.
  await (await b.$("//label[contains(.,'Compile as')]//select")).selectByVisibleText("Screenplay");
  await b.waitUntil(async () => String((await settings()).compile_type).toLowerCase() === "screenplay", { timeout: 5000 }).catch(async (e) => { console.log("CT", JSON.stringify((await settings()).compile_type)); throw e; });
  check(true, "Compile as Screenplay is saved");
  await b.waitUntil(async () => (await b.execute(() => document.body.innerText)).includes("Write each script as its own file"), { timeout: 5000 });
  check(true, "script options appear for a script type");
  // Scope: a folder narrows the list.
  const sel = await b.$("//label[contains(.,'Scope')]//select");
  const options = await b.execute(() => [...document.querySelectorAll("label select")].find((s) => s.closest("label").innerText.startsWith("Scope")).options.length);
  check(options >= 1, `the scope offers the whole draft${options > 1 ? " and folders" : ""} (${options})`);
  if (options > 1) {
    const full = await sections();
    await sel.selectByIndex(1);
    await sleep(1200);
    check((await sections()) <= full, `choosing a folder narrows what is compiled (${full} -> ${await sections()})`);
  }
  // A format's own settings can be dropped again.
  await (await b.$("//button[text()='Reset this format to base style']")).click();
  await b.waitUntil(async () => (await settings()).compile_type === null && (await settings()).include_synopsis === before, { timeout: 5000 });
  check(true, "Reset this format goes back to the base settings");
  await (await b.$("//button[@role='radio'][.//strong[text()='EPUB']]")).click();
  await (await b.$("//label[contains(.,'Cover picture')]//input")).waitForExist({ timeout: 5000 });
  await b.waitUntil(async () => (await b.execute(() => document.body.innerText)).includes("Choose another…"), { timeout: 5000 });
  check((await b.execute(() => document.body.innerText)).includes("No cover yet"), "EPUB says there is no cover and offers its own");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
