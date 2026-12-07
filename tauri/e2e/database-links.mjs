// Database item editor: title and colour are saved, tags used elsewhere are suggested,
// "Linked from" and "Appearances" are shown, and an appearance opens the document at that place.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "database" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//button[text()='+ New item']")).waitForExist({ timeout: 15000 });
  const call = (command, payload) => b.execute((command, payload) => new Promise((ok) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload }).then(ok)), command, payload);
  const target = (await call("item.add", { kind: "Place", title: "Zebra Quay", tags: ["aatide"] })).data.id;
  const other = (await call("item.add", { kind: "Prop", title: "Brass Sextant" })).data.id;
  await call("item.update", { id: other, notes: { paragraphs: [{ style_id: "body", content: [{ type: "text", text: "Found at Zebra Quay", marks: [], link: `item:${target}` }] }] } });
  const pick = async (title) => (await b.$(`(//li/button[.//strong[contains(.,'${title}')]])[1]`)).click();
  const text = () => b.execute(() => document.body.textContent);
  await sleep(800);
  await pick("Zebra Quay");
  await b.waitUntil(async () => (await text()).includes("Linked from"), { timeout: 8000 });
  await b.waitUntil(async () => (await text()).includes("Brass Sextant"), { timeout: 5000 }).catch(() => {});
  check(await b.execute(() => [...document.querySelectorAll("h2")].find((h) => h.textContent === "Linked from")?.nextElementSibling?.textContent.includes("Brass Sextant") ?? false), "Linked from names the item that links here");
  await (await b.$("button[aria-label='Colour 2']")).click();
  const title = await b.$("input[aria-label='Title']");
  await b.execute((e) => { e.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, "Zebra Wharf"); e.dispatchEvent(new Event("input", { bubbles: true })); e.blur(); }, title);
  await b.waitUntil(async () => (await call("item.get", { id: target })).data.item.title === "Zebra Wharf", { timeout: 5000 }).catch(() => {});
  const item = (await call("item.get", { id: target })).data.item;
  check(item.title === "Zebra Wharf" && item.color === 2, `title and colour are saved (${item.title}, ${item.color})`);
  await pick("Brass Sextant");
  const suggestion = await b.$("//button[.='+ #aatide']");
  await suggestion.waitForExist({ timeout: 5000 });
  await suggestion.click();
  await b.waitUntil(async () => (await call("item.get", { id: other })).data.item.tags.includes("aatide"), { timeout: 5000 }).catch(() => {});
  check((await call("item.get", { id: other })).data.item.tags.includes("aatide"), "a tag used elsewhere is added with one click");
  await pick("Mara");
  const first = await b.$("(//h2[text()='Appearances']/following-sibling::ul[1]//button)[1]");
  await first.waitForExist({ timeout: 8000 });
  check(true, "Appearances lists where a character is named");
  await first.click();
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 10000 });
  await sleep(800);
  const before = await b.execute(() => { const s = getSelection(); return s.anchorNode ? (s.anchorNode.textContent ?? "").slice(s.anchorOffset, s.anchorOffset + 12) : ""; });
  check(before.startsWith("Mara"), `the appearance opens with the caret at the name (${JSON.stringify(before)})`);
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
