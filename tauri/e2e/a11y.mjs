// Keyboard and screen-reader audit: on every page each control has a name, and Tab walks through controls.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 120000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
const nameless = () =>
  [...document.querySelectorAll("button, input, select, textarea, [role=button], [role=menuitem], [role=tab], [role=radio]")]
    .filter((e) => e.offsetParent !== null && !e.closest("[aria-hidden=true]") && e.type !== "hidden" && !e.closest(".ProseMirror"))
    .filter((e) => {
      const name = (e.getAttribute("aria-label") || e.getAttribute("aria-labelledby") || e.getAttribute("title") || e.innerText || "").trim();
      const labelled = e.labels && [...e.labels].some((l) => (l.innerText || "").trim());
      const wrapped = e.closest("label") && (e.closest("label").innerText || "").trim();
      return !name && !labelled && !wrapped && !e.getAttribute("placeholder");
    })
    .map((e) => `${e.tagName.toLowerCase()}${e.type ? `[${e.type}]` : ""}.${String(e.className).split(" ")[0]}`);
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  const count = (await b.$$("nav[aria-label='Pages'] button")).length;
  for (let i = 0; i < count; i++) {
    const button = (await b.$$("nav[aria-label='Pages'] button"))[i];
    const label = (await button.getText()).replace(/\n/g, " ");
    await button.click();
    await sleep(900);
    const bad = await b.execute(nameless);
    check(bad.length === 0, `${label}: every control has a name${bad.length ? " (missing on " + [...new Set(bad)].join(", ") + ")" : ""}`);
  }
  await (await b.$$("nav[aria-label='Pages'] button"))[0].click();
  await sleep(600);
  await b.execute(() => document.activeElement && document.activeElement.blur());
  const seen = new Set();
  for (let i = 0; i < 25; i++) {
    await b.keys(["Tab"]);
    const id = await b.execute(() => {
      const e = document.activeElement;
      return e ? `${e.tagName}|${e.getAttribute("aria-label") || e.innerText || e.className}`.slice(0, 60) : "";
    });
    seen.add(id);
  }
  check(seen.size >= 15, `Tab moves through distinct controls (${seen.size} of 25 steps)`);
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
