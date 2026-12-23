// Outline, Corkboard and Database: Print lays out a sheet with only the report on it.
// Test runs (PORTMANTEAU_SHOTS) open no print dialog; the page is kept as HTML in shots/tauri.
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const shots = resolve(here, "../../shots/tauri");
mkdirSync(shots, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 90000).unref();
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };

for (const view of ["outline", "corkboard", "database"]) {
  const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: view }, stdio: "inherit" });
  try {
    await sleep(1500);
    const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
    const button = await b.$("//button[text()='Print…']");
    await button.waitForClickable({ timeout: 15000 });
    await button.click();
    await (await b.$("[data-print-sheet]")).waitForExist({ timeout: 5000 });
    const sheet = await b.execute(() => document.querySelector("[data-print-sheet]")?.textContent ?? "");
    check(sheet.includes(view === "database" ? "Mara Venn" : "Chapter One"), `${view}: the sheet lists the rows`);
    // WebKitWebDriver cannot print, so keep the page with its styles to print elsewhere.
    const page = await b.execute(() => {
      const styles = [...document.styleSheets].map((sheet) => [...sheet.cssRules].map((r) => r.cssText).join("\n")).join("\n");
      return `<!doctype html><meta charset="utf-8"><style>${styles}</style><body>${document.body.innerHTML.replace(/<script[\s\S]*?<\/script>/g, "")}</body>`;
    });
    writeFileSync(resolve(shots, `print-${view}.html`), page);
    await b.deleteSession();
  } finally { driver.kill(); await sleep(300); }
}
process.exit(failed ? 1 : 0);
