// Versions: take a snapshot in the inspector, then the Versions page lists it, compares it,
// and saves a checkpoint; the fourteen-day chart is there.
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
  await (await b.$("//button[@role='tab'][text()='Versions']")).click();
  const name = await b.$("input[aria-label='Version name']");
  await name.waitForExist({ timeout: 5000 });
  await name.setValue("Before edits");
  // The typed letters can still be arriving when setValue returns.
  await b.waitUntil(async () => (await name.getValue()) === "Before edits", { timeout: 10000 });
  await (await b.$("//button[text()='Take snapshot']")).click();
  await b.waitUntil(async () => (await b.execute(() => document.body.innerText)).includes("Before edits"), { timeout: 5000 });
  check(true, "the inspector lists the new version");
  check((await b.execute(() => document.body.innerText)).includes("latest"), "the newest version is marked latest");
  await (await b.$("nav button[aria-label='Versions'], nav button[title='Versions']")).click();
  await (await b.$("//h1[text()='Versions']")).waitForExist({ timeout: 5000 });
  check(await b.execute(() => !!document.querySelector("[role=img][aria-label*='14 days']")), "the fourteen-day chart is shown");
  check((await b.execute(() => document.body.innerText)).includes("Before edits"), "the Versions page lists the snapshot");
  const label = await b.$("input[aria-label='Checkpoint label']");
  await label.setValue("Milestone one");
  await (await b.$("//button[text()='Save checkpoint']")).click();
  await b.waitUntil(async () => (await b.execute(() => document.body.innerText)).includes("Milestone one"), { timeout: 5000 });
  check(true, "a saved checkpoint is listed");
  await (await b.$("(//ul[@aria-label='Checkpoints']//button[text()='Compare'])[1]")).click();
  await (await b.$("dialog[aria-label='Compare checkpoint']")).waitForExist({ timeout: 5000 });
  check((await b.execute(() => document.querySelector("dialog[aria-label='Compare checkpoint']").innerText)).includes("Restore this checkpoint"), "a checkpoint can be compared with the project");
  await (await b.$("//dialog[@aria-label='Compare checkpoint']//button[text()='Close']")).click();
  await (await b.$("(//ul[@aria-label='Snapshots']//li[contains(.,'Before edits')]//button[text()='Compare'])[1]")).click();
  await (await b.$("dialog[aria-label='Compare version']")).waitForExist({ timeout: 5000 });
  const text = await b.execute(() => document.querySelector("dialog[aria-label='Compare version']").innerText);
  check(text.includes("0 added · 0 removed") && text.includes("Restore this version"), "comparing an unchanged version shows 0 changes and offers Restore");
  // Change the text, then take one change back from the comparison.
  await (await b.$("//dialog[@aria-label='Compare version']//button[text()='Close']")).click();
  const wrote = await b.execute(() => new Promise((ok) => {
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("document.list", {}).then((rows) => call("document.get", { id: rows.data.find((x) => x.title.startsWith("Chapter One")).id }))
      .then((d) => { const content = d.data.content; content.paragraphs.push({ style_id: "body", content: [{ type: "text", text: "A brand new paragraph.", marks: [] }] }); return call("document.update", { id: d.data.id, content }); })
      .then((r) => ok(r), (e) => ok(String(e)));
  }));
  check(wrote.ok === true, "a paragraph was added after the snapshot");
  await sleep(800);
  await (await b.$("(//ul[@aria-label='Snapshots']//li[contains(.,'Before edits')]//button[text()='Compare'])[1]")).click();
  const dialog = () => b.execute(() => document.querySelector("dialog[aria-label='Compare version']")?.innerText ?? "");
  await b.waitUntil(async () => (await dialog()).includes("A brand new paragraph."), { timeout: 5000 }).catch(() => {});
  const tall = await b.execute(() => document.querySelector("dialog[aria-label='Compare version']").lastElementChild.getBoundingClientRect().height);
  check(tall > 200, `the comparison has room for the text (${Math.round(tall)} px)`);
  check((await dialog()).includes("A brand new paragraph."), "the comparison shows the added paragraph");
  const undo = await b.$("//dialog[@aria-label='Compare version']//button[text()='Undo this change']");
  check(await undo.isExisting(), "an added paragraph offers Undo this change");
  if (await undo.isExisting()) {
    await undo.click();
    await b.waitUntil(async () => !(await dialog()).includes("A brand new paragraph."), { timeout: 5000 }).catch(() => {});
    check(!(await dialog()).includes("A brand new paragraph."), "undoing the change removes the paragraph");
  }
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
