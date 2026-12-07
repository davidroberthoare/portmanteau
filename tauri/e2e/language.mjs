// `npm run e2e:language`: choosing French repaints the window in French; choosing English brings it back.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 60000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "settings" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  const select = await b.$("select[aria-label='Interface language']");
  await select.waitForExist({ timeout: 15000 });
  const options = await select.$$("option");
  check(options.length >= 3, `the language list has English, French and Spanish (${options.length})`);
  await select.selectByAttribute("value", "fr");
  await sleep(1200);
  const french = await b.execute(() => document.body.innerText);
  check(french.includes("Langue de l’interface") && french.includes("Écrire"), "French texts show after choosing French");
  const spell = () => b.execute(() => window.__TAURI_INTERNALS__.invoke("execute", { command: "spell.language", payload: {} }).then((r) => r.data.language));
  check((await spell()) === "fr_FR", "the spelling language follows French");
  await (await b.$("select[aria-label='Langue de l’interface']")).selectByAttribute("value", "en");
  await sleep(1200);
  check((await b.execute(() => document.body.innerText)).includes("Interface language"), "English comes back");
  check((await spell()).startsWith("en"), "the spelling language goes back to English");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
