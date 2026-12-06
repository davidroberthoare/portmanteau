// `npm run e2e:spelling`: a misspelled word gets a mark after a pause; clicking it offers
// suggestions; choosing one replaces the word and the mark goes.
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
  await b.keys(" The gardn grew.");
  await sleep(2500);
  const marked = await b.execute(() => [...document.querySelectorAll(".pm-spell")].map((e) => e.textContent));
  check(marked.includes("gardn"), `the misspelled word is marked (${marked.join(",")})`);
  await (await b.$(".pm-spell")).click();
  await sleep(500);
  const options = await b.execute(() => [...document.querySelectorAll("[role=dialog] button")].map((e) => e.textContent));
  check(options.includes("garden"), `the popover suggests garden (${options.join(",")})`);
  await (await b.$("//button[text()='garden']")).click();
  await sleep(2500);
  const text = await b.execute(() => document.querySelector(".ProseMirror[data-page]").lastElementChild.textContent);
  const left = await b.execute(() => document.querySelectorAll(".pm-spell").length);
  check(text.includes("The garden grew."), "the suggestion replaced the word");
  check(left === 0, "the mark is gone");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
