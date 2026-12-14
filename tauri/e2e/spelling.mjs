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
  const button = "//div[@role='toolbar']//button[starts-with(.,'Spelling and grammar')]";
  const count = await b.execute(() => [...document.querySelectorAll("[role=toolbar] button")].find((e) => e.textContent.startsWith("Spelling and grammar"))?.textContent ?? "");
  check(/\d/.test(count), `the toolbar button counts what is marked (${count})`);
  await (await b.$(button)).click();
  await (await b.$("aside[aria-label='Spelling and grammar'] li button")).waitForExist({ timeout: 5000 });
  await (await b.$("//aside[@aria-label='Spelling and grammar']//li/button[contains(.,'gardn')]")).click();
  await sleep(800);
  const offered = await b.execute(() => [...document.querySelectorAll("aside[aria-label='Spelling and grammar'] li[data-open] button")].map((e) => e.textContent));
  check(offered.includes("garden") && offered.includes("Ignore in this project"), "the panel offers the suggestions for the chosen word");
  await (await b.$(button)).click();
  await sleep(300);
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
  // The synopsis in the inspector is spell-checked too.
  await b.execute(() => {
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("document.list", {}).then((rows) => call("document.update", { id: rows.data.find((x) => x.title.startsWith("Chapter One")).id, synopsis: "A gardn at night." }));
  });
  await b.waitUntil(async () => b.execute(() => document.querySelectorAll("[aria-label=Synopsis].ProseMirror .pm-spell").length > 0), { timeout: 10000 }).catch(() => {});
  check(await b.execute(() => document.querySelectorAll("[aria-label=Synopsis].ProseMirror .pm-spell").length > 0), "a misspelled word in the synopsis is marked");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
