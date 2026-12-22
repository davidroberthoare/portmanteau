// Compile: pick a format, change a setting, write a real file and see its path listed.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const out = "/tmp/claude-1000/compile-out";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 80000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "compile" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//h1[text()='Compile']")).waitForExist({ timeout: 15000 });
  await (await b.$("button[role=radio]:nth-child(2)")).waitForExist();
  await b.saveScreenshot(resolve(here, "../../shots/tauri/compile.png"));
  await b.waitUntil(async () => (await b.$$("svg[role=img]")).length > 0, { timeout: 20000 });
  const pages = await b.execute(() => [...document.querySelectorAll("svg[role=img]")].map((e) => e.querySelectorAll("text").length));
  check(pages.length >= 1 && pages.some((n) => n > 3), `page preview shows pages with text (${pages.join(",")})`);
  await b.execute(() => document.querySelector("svg[role=img]").scrollIntoView({ block: "start" }));
  await sleep(400);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/compile-preview.png"));
  await b.execute(() => document.querySelector("main").scrollTo(0, 0));
  // Page setup: custom margins and a running head are saved with the format's settings.
  const fill = (el, v) => b.execute((e, v) => { e.focus(); const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set; set.call(e, v); e.dispatchEvent(new Event("input", { bubbles: true })); }, el, v);
  const settingsNow = () => b.execute(() => new Promise((ok) => window.__TAURI_INTERNALS__.invoke("execute", { command: "export.settings.get", payload: { format: "PDF" } }).then((r) => ok(r.data))));
  await (await b.$("//label[contains(.,'Automatic margins')]//input")).click();
  const left = await b.$("input[aria-label='Margin: left']");
  await left.waitForExist({ timeout: 5000 });
  await fill(left, "99");
  await b.execute(() => document.activeElement?.blur());
  await sleep(1200);
  check((await settingsNow()).margins?.left === 99, "a custom left margin is saved");
  const head = await b.$("input[aria-label='Every page: Header Centre']");
  await fill(head, "{title}");
  await b.execute(() => document.activeElement?.blur());
  await sleep(1200);
  check((await settingsNow()).header_footer.body.odd.header[1] === "{title}", "a running head is saved");
  await (await b.$("//label[contains(.,'Automatic margins')]//input")).click();
  await sleep(800);
  check((await settingsNow()).margins === null, "Automatic margins goes back to automatic");
  // Per-format type: the body size is saved for PDF only.
  const bodySize = await b.$("//h2[text()='Type for this format']/following::input[@aria-label='Size'][1]");
  await fill(bodySize, "13");
  await b.execute(() => document.activeElement?.blur());
  await sleep(1000);
  check((await settingsNow()).styles.body.size === 13, "the type for this format is saved");
  // Contents placement: pick the first front-matter document.
  const placed = await b.$("select[aria-label='Contents placed']");
  const opts = await placed.$$("option");
  check(opts.length >= 2, `Contents placement offers front matter (${opts.length} options)`);
  if (opts.length >= 2) {
    await placed.selectByIndex(1);
    await sleep(900);
    check(Boolean((await settingsNow()).toc_after), "the Contents placement is saved");
  }
  const radios = await b.$$("button[role=radio]");
  check(radios.length === 9, `nine format cards (${radios.length})`);
  const names = await b.execute(() => [...document.querySelectorAll("button[role=radio] strong")].map((e) => e.textContent));
  await radios[names.indexOf("Word (.docx)")].click();
  await sleep(1500);
  const labels = await b.execute(() => [...document.querySelectorAll("label")].map((l) => l.textContent));
  check(labels.some((l) => l.startsWith("Comments, for an editor")), "Word offers to carry comments");
  check(labels.includes("Keep links as links"), "Word offers to keep links");
  await b.saveScreenshot(resolve(import.meta.dirname, "../../shots/tauri/compile-word.png"));
  await radios[names.indexOf("Markdown")].click();
  await sleep(500);
  const folder = await b.$("input[aria-label=Folder]");
  await folder.setValue(out);
  await sleep(500);
  await b.execute(() => document.activeElement?.blur());
  await sleep(800);
  await (await b.$("//button[starts-with(text(),'Compile Markdown')]")).click();
  await (await b.$("[role=status]")).waitForExist({ timeout: 20000 });
  const written = await b.execute(() => document.querySelector("[role=status]").innerText);
  console.log(written.replace(/\n/g, " "));
  check(written.includes(out), "the written file is listed under the chosen folder");
  const file = written.split("\n").map((l) => l.trim()).find((l) => l.startsWith(out));
  check(Boolean(file) && existsSync(file), `the file exists on disk (${file})`);
  // The top bar's Compile button repeats it with the same settings.
  const { unlinkSync } = await import("node:fs");
  unlinkSync(file);
  await (await b.$("//header//button[text()='Compile']")).click();
  await sleep(2500);
  check(existsSync(file), "the top bar's Compile button writes the file again");
  const toast = await b.execute(() => document.querySelector("[role=log]")?.innerText ?? "");
  check(toast.includes("Compiled Markdown") && toast.includes(out), "the notice floats with the written file as a link");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
