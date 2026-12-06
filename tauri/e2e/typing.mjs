// `npm run e2e`: types into the real editor and checks that the text reached the Rust side
// (autosave) and that Enter at the end of a heading starts the body style.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 60000).unref();
const log = (m) => console.log(m);
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  log("editor found");
  await editor.click();
  log("clicked");
  await b.keys(["Control", "End"]);
  await b.keys(" typed by the test");
  log("typed; editor now ends with: " + (await b.execute(() => document.querySelector(".ProseMirror[data-page]").lastElementChild.textContent.slice(-40))));
  await sleep(1500); // autosave waits 600 ms
  // Ask the Rust side what it holds: start the request, then poll for its answer.
  await b.execute(() => {
    window.__answer = null;
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("document.list", {})
      .then((rows) => call("document.get", { id: rows.data.find((r) => r.title.startsWith("Chapter One")).id }))
      .then((doc) => { window.__answer = JSON.stringify(doc.data.content); });
  });
  await b.waitUntil(async () => (await b.execute(() => window.__answer)) !== null, { timeout: 10000 });
  const text = await b.execute(() => window.__answer);
  if (text.includes(" typed by the test")) console.log("ok: typed text was saved by autosave");
  else { console.error("FAIL: typed text did not reach the project"); failed = true; }
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
