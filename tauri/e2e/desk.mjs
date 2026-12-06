// Command desk: search, pick a command, run it, read the reply.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "agent" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.waitUntil(async () => (await b.$$("//strong[text()='stats']")).length > 0, { timeout: 15000 });
  await (await b.$("input[aria-label='Search commands']")).setValue("stats.ana");
  await sleep(500);
  const listed = await b.execute(() => [...document.querySelectorAll("section ul li strong")].map((e) => e.textContent));
  check(listed.length === 1 && listed[0] === "stats.analysis", `search narrows the list (${listed.join(",")})`);
  await (await b.$("//strong[text()='stats.analysis']")).click();
  await (await b.$("textarea[aria-label=Payload]")).setValue("{}");
  await (await b.$("//button[text()='Run']")).click();
  await sleep(1200);
  const reply = await b.execute(() => document.querySelector("pre").innerText);
  check(reply.includes('"ok": true') && reply.includes("reading_ease"), "Run shows the reply");
  await b.saveScreenshot(resolve(here, "../../shots/tauri/desk.png"));
  await (await b.$("//button[text()='Clear']")).click();
  const cleared = await b.execute(() => document.querySelector("pre").innerText);
  check(!cleared.includes("reading_ease"), "Clear empties the reply");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
