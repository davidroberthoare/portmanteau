// Binder: New document adds a row, the context menu moves it, and the row follows.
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
  const count = () => b.execute(() => document.querySelectorAll("[role=treeitem]").length);
  const selectedAt = () => b.execute(() => [...document.querySelectorAll("[role=treeitem]")].findIndex((e) => e.getAttribute("aria-selected") === "true"));
  const before = await count();
  await (await b.$("//button[text()='New document']")).click();
  await sleep(1000);
  check((await count()) === before + 1, `a row was added (${before} -> ${await count()})`);
  const at = await selectedAt();
  await b.execute((i) => {
    const el = document.querySelectorAll("[role=treeitem]")[i];
    const r = el.getBoundingClientRect();
    el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 20, clientY: r.top + 5 }));
  }, at);
  await (await b.$("//button[@role='menuitem'][text()='Move up']")).click();
  await sleep(800);
  const now = await selectedAt();
  check(now === at - 1, `Move up moved the row (${at} -> ${now})`);
  // A folder opens its page: what is inside it.
  await b.execute(() => { const f = [...document.querySelectorAll("[role=treeitem]")].find((e) => e.querySelector("span[aria-label]")); f?.click(); });
  await sleep(600);
  check(await b.execute(() => !!document.querySelector("main ul") && document.querySelector("main h1")?.innerText.length > 0), "selecting a folder lists its contents");
  const side = await b.execute(() => document.querySelector("aside")?.innerText ?? "");
  check(/Novel|Film|Television|Theatre|Mixed media/i.test(side) && /Collections/i.test(side), "the binder names the project kind and lists Collections");
  await (await b.$("//aside//button[contains(.,'Research notes')]")).click();
  await sleep(500);
  check(await b.execute(() => !!document.querySelector("h1") && /Research/.test(document.querySelector("h1").innerText)), "Collections > Research notes opens Research");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
