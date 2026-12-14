// Inspector, Document tab: status, label, the three compile switches and the word target are saved.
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
  const doc = () => b.execute(() => new Promise((ok) => {
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("document.list", {}).then((rows) => call("document.get", { id: rows.data.find((x) => x.title.startsWith("Chapter One")).id })).then((d) => ok(d.data));
  }));
  const saved = async (what, test) => {
    await b.waitUntil(async () => test(await doc()), { timeout: 6000 }).catch(() => {});
    check(test(await doc()), what);
  };
  await (await b.$("//label[span[text()='Status']]//select")).selectByVisibleText("Revised");
  await saved("the status is saved", (d) => d.status === "Revised");
  const label = await b.$("//label[span[text()='Label']]//select");
  await label.selectByIndex(1);
  await saved("the label is saved", (d) => d.label !== "");
  for (const [name, key] of [["Include in compile", "include_in_export"], ["List in Contents", "list_in_contents"], ["Print title above text", "show_title"]]) {
    const before = (await doc())[key];
    await (await b.$(`//label[contains(.,'${name}')]//input`)).click();
    await saved(`"${name}" is saved`, (d) => d[key] !== before);
  }
  const target = await b.$("//label[span[text()='Word target']]//input");
  await b.execute((e) => { e.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, "1234"); e.dispatchEvent(new Event("input", { bubbles: true })); e.blur(); }, target);
  await saved("the word target is saved", (d) => d.word_target === 1234);
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
