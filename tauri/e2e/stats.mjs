// Statistics window: opens from the top bar, shows each tab, saves a goal.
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
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await (await b.$("header button[aria-label='Statistics']")).click();
  await sleep(600);
  const dlg = () => b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "");
  await b.saveScreenshot(resolve(dirname(fileURLToPath(import.meta.url)), "../../shots/tauri/stats.png"));
  check((await dlg()).includes("All time"), "Overview shows the totals table");
  for (const [tab, expect] of [["Charts", "by hour of the day"], ["Documents", "Document"], ["Writing style", "Most used words"], ["Goals & badges", "Badges"]]) {
    await (await b.$(`//dialog//button[@role='tab'][text()='${tab}']`)).click();
    await sleep(600);
    check((await dlg()).toLowerCase().includes(expect.toLowerCase()) || (tab === "Documents" && (await dlg()).includes("Nothing has been recorded")), `${tab} tab shows "${expect}"`);
  }
  const input = (await b.$$("dialog[open] input[type=number]"))[0];
  // The driver's own "clear" leaves the field, which saves 0; set the value as typing would.
  await b.execute((e) => { e.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, "750"); e.dispatchEvent(new Event("input", { bubbles: true })); }, input);
  await sleep(500);
  await b.execute(() => document.activeElement?.blur());
  await sleep(800);
  const goal = await b.execute(() => document.querySelector("dialog[open] input[type=number]").value);
  check(goal === "750", `daily goal saved (${goal})`);
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
