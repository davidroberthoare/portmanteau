// Sharing by link from the desktop app: its web view must be able to encrypt and to reach a
// relay. PHP's built-in server runs relay/relay.php on this computer; skipped without PHP.
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { remote } from "webdriverio";

if (spawnSync("php", ["-v"]).status !== 0) { console.log("ok: skipped, PHP is not installed"); process.exit(0); }
const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const work = resolve(root, `shots/tauri/links-work-${Date.now()}`);
const site = resolve(work, "site");
const book = resolve(work, "Book.portmanteau");
mkdirSync(site, { recursive: true });
copyFileSync(resolve(root, "relay/relay.php"), resolve(site, "relay.php"));
const key = "test-key-only-for-this-run";
writeFileSync(resolve(site, "relay-config.php"), `<?php return ['key' => '${key}'];\n`);
const made = spawnSync(resolve(root, "target/debug/portmanteau-cli"), ["project.save", JSON.stringify({ path: book })]);
if (made.status !== 0) { console.log(`FAIL: could not make a project: ${made.stderr}`); process.exit(1); }

const port = 8792;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 100000).unref();
const php = spawn("php", ["-S", `127.0.0.1:${port}`, "-t", site], { stdio: "ignore" });
// Its own data folder, so nothing is left in the writer's app.
const driver = spawn("tauri-driver", [], { env: { ...process.env, XDG_DATA_HOME: resolve(work, "data"), PORTMANTEAU_SHOTS: "1", PORTMANTEAU_PROJECT: book }, stdio: "inherit" });
process.on("exit", () => { php.kill(); driver.kill(); });
let failed = false;
let session;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: resolve(root, "target/debug/portmanteau-desktop") } } });
  session = b;
  await b.waitUntil(async () => (await b.execute(() => document.querySelectorAll(".ProseMirror").length)) > 0, { timeout: 15000 });
  await sleep(800);
  const dialog = () => b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "");
  const click = async (text) => {
    await b.execute((t) => [...document.querySelectorAll("button, dialog[open] label")].find((x) => x.textContent.trim().startsWith(t))?.click(), text);
    await sleep(400);
  };
  const type = async (selector, value) => {
    const field = await b.$(selector);
    await field.setValue(value);
    await b.waitUntil(async () => (await field.getValue()) === value, { timeout: 5000 });
  };
  await click("File");
  await click("Share with someone");
  await type("dialog[open] input:not([type=checkbox]):not([type=radio])", "Sam");
  await click("As a link");
  await type("//dialog[@open]//label[contains(.,'Server address')]//input", `http://127.0.0.1:${port}/`);
  await type("dialog[open] input[type=password]", key);
  await click("Make the link");
  await b.waitUntil(async () => (await dialog()).includes("Link for Sam"), { timeout: 15000, timeoutMsg: `no link; the screen says: ${await b.execute(() => document.querySelector("[role=log]")?.textContent)}` });
  check(true, "the desktop app makes a link");
  check(readdirSync(resolve(site, "relay-data")).length === 2, "the server holds the encrypted copy");
  await b.execute(() => [...document.querySelectorAll("dialog[open] button")].find((x) => x.textContent.trim() === "Close")?.click());
  await b.waitUntil(async () => (await dialog()) === "", { timeout: 5000, timeoutMsg: "the link window stayed open" });
  await click("File");
  await click("Shared links");
  await b.waitUntil(async () => (await dialog()).includes("Nothing sent back yet"), { timeout: 10000, timeoutMsg: `no answer about replies: ${await dialog()}` });
  check(true, "the desktop app can ask the server what came back");
  const link = await b.execute(() => {
    const s = JSON.parse(localStorage.getItem("pm.share.sent"))[0];
    return `${s.server}index.html#share=${s.id}.${s.key}`;
  });
  await b.execute(() => [...document.querySelectorAll("dialog[open] button")].find((x) => x.textContent.trim() === "Close")?.click());
  await sleep(500);
  await click("File");
  await click("Open a shared link");
  await type("dialog[open] input", link);
  // The folder picker is the system's own, so only check the link is accepted.
  const ready = await b.execute(() => !document.querySelector("dialog[open] button[type=submit]").disabled);
  check(ready, "a pasted link is accepted on the desktop");
} catch (e) {
  console.log(`FAIL: ${e.message}`);
  failed = true;
} finally {
  await session?.deleteSession().catch(() => {});
  driver.kill();
  php.kill();
}
process.exit(failed ? 1 : 0);
