// @ mentions: type @ and a name, pick from the list; the text becomes a link to the database item.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 80000).unref();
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
  await b.keys(["Control"]);
  await b.keys(" @Ma".split(""));
  await (await b.$("ul[role=listbox]")).waitForExist({ timeout: 8000 });
  const options = await b.execute(() => [...document.querySelectorAll("ul[role=listbox] li")].map((e) => e.innerText));
  check(options.length > 0, `the list offers matches (${options.join(" | ")})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/mention.png"));
  await b.keys(["Enter"]);
  await sleep(600);
  const link = await b.execute(() => [...document.querySelectorAll(".ProseMirror[data-page] a")].map((a) => a.getAttribute("href")));
  check(link.some((h) => h && (h.startsWith("item:") || h.startsWith("note:"))), `the choice became a link (${link.join(",")})`);
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
