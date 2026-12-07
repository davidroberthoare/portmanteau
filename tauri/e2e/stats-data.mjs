// Statistics with recorded work: totals, streak, the three charts, the per-document table,
// and the "how it reads" figures for the manuscript and for one document.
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
  const call = (command, payload) => b.execute((command, payload) => new Promise((ok) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload }).then(ok)), command, payload);
  const doc = (await call("document.list", {})).data.find((x) => x.title.startsWith("Chapter One")).id;
  const now = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  const hour = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(now.getHours())}`;
  await call("stats.record", { hour, doc, typing_secs: 600, reading_secs: 120, added: 4321, edited: 11, deleted: 7 });
  await (await b.$("header button[aria-label='Statistics']")).click();
  const dlg = () => b.execute(() => document.querySelector("dialog[open]")?.textContent ?? "");
  await b.waitUntil(async () => (await dlg()).includes("All time"), { timeout: 8000 });
  await b.waitUntil(async () => (await dlg()).includes("4321"), { timeout: 5000 }).catch(() => {});
  const first = await dlg();
  const today = await b.execute(() => Number(document.querySelector("dialog[open] tbody tr td").textContent));
  check(today >= 4321 && first.includes("days in a row") && first.includes("words per hour of typing"), `Overview shows the recorded words and the streak (${today} today)`);
  const tab = async (name) => { await (await b.$(`//dialog//button[@role='tab'][text()='${name}']`)).click(); await sleep(600); };
  await tab("Charts");
  const charts = await b.execute(() => [...document.querySelectorAll("dialog[open] [role=img]")].map((e) => e.getAttribute("aria-label")));
  check(charts.length === 3, `three charts: by day, week and hour (${charts.length})`);
  await tab("Documents");
  const rows = await b.execute(() => [...document.querySelectorAll("dialog[open] tbody tr")].map((r) => r.textContent));
  check((await b.execute(() => [...document.querySelectorAll("dialog[open] tbody tr")].some((r) => r.textContent.includes("Chapter One") && Number(r.querySelectorAll("td")[1].textContent) >= 4321))), "the document table has the chapter's figures");
  await tab("Writing style");
  await b.waitUntil(async () => (await dlg()).includes("Most used words"), { timeout: 8000 }).catch(() => {});
  const whole = await dlg();
  check(["words in an average sentence", "reading ease", "of the words are dialogue", "words ending in -ly", "different words", "Most used words"].every((t) => whole.includes(t)), "How it reads lists the figures for the manuscript");
  await (await b.$("//dialog//label[.//span[text()='Analyse']]//select")).selectByVisibleText("Chapter One · The Cartographer");
  await b.waitUntil(async () => (await dlg()) !== whole, { timeout: 5000 }).catch(() => {});
  check((await dlg()) !== whole && (await dlg()).includes("Most used words"), "one document can be analysed on its own");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
