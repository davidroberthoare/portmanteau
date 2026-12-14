// Third review round: clicking an @ match, a heading starting a new document, picking several binder rows, New special.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 150000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await b.setWindowSize(1440, 930);
  const editor = await b.$(".ProseMirror[data-page]");
  await editor.waitForExist({ timeout: 15000 });
  await sleep(800);
  // 1. a mouse click on an @ match inserts it
  await editor.click();
  await b.keys(["Control", "End"]);
  await b.keys(["Control"]);
  await b.keys(" @Ma".split(""));
  await (await b.$("ul[role=listbox]")).waitForExist({ timeout: 8000 });
  await (await b.$$("ul[role=listbox] li"))[0].click();
  await sleep(600);
  const links = await b.execute(() => [...document.querySelectorAll(".ProseMirror[data-page] a")].map((a) => a.getAttribute("href")));
  check(links.some((h) => h && /^(item|note):/.test(h)), `clicking an @ match inserts it (${links.join(",")})`);
  // 2. Enter at the end of a chapter heading starts a new document
  await b.keys(["Control", "End"]); await b.keys(["Control"]);
  await b.keys(["Enter"]);
  await b.execute(() => { const s = document.querySelector("[aria-label='Paragraph style']"); const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set; set.call(s, "chapter-heading"); s.dispatchEvent(new Event("change", { bubbles: true })); });
  await b.keys("Second Part".split(""));
  const before = await b.execute(() => document.querySelectorAll("[role=treeitem]").length);
  await b.keys(["Enter"]);
  await sleep(2500);
  const after = await b.execute(() => [...document.querySelectorAll("[role=treeitem]")].map((e) => e.textContent));
  check(after.length === before + 1 && after.some((t) => t.startsWith("Second Part")), `the heading started a new document (${before} -> ${after.length})`);
  const title = await b.execute(() => document.querySelector("input[aria-label=Title]")?.value);
  check(title === "Second Part", `and the editor moved to it (${title})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/round3-split.png"));
  // 3. deleting the heading offers to merge back
  await b.keys(["Control", "Home"]); await b.keys(["Control"]);
  await b.keys(["Shift", "End"]); await b.keys(["Shift"]);
  await b.keys(["Delete"]);
  await sleep(2500);
  const bar = await b.execute(() => [...document.querySelectorAll("[role=status] button")].map((e) => e.textContent));
  check(bar.some((t) => t.startsWith("Merge into")), `an emptied heading offers the merge (${bar.join("|")})`);
  await (await b.$("//div[@role='status']//button[starts-with(.,'Merge into')]")).click();
  await sleep(2000);
  const merged = await b.execute(() => [...document.querySelectorAll("[role=treeitem]")].map((e) => e.textContent));
  check(merged.length === before, `merging removed the extra document (${merged.length})`);
  // 4. picking several binder rows
  const rows = await b.$$("[role=treeitem]");
  await rows[2].click();
  await b.execute((el) => el.dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true })), rows[4]);
  await sleep(300);
  const picked = await b.execute(() => document.querySelectorAll("[role=treeitem][aria-selected=true]").length);
  check(picked >= 2, `shift-click picks a range (${picked})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/round3-multi.png"));
  // 5. New special in front matter
  const front = await b.$("//button[@role='treeitem'][contains(.,'Front Matter')]");
  await front.scrollIntoView();
  await b.execute((el) => { const r = el.getBoundingClientRect(); el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + 20, clientY: r.top + 5, button: 2 })); }, front);
  await sleep(400);
  console.log("menu:", await b.execute(() => [...document.querySelectorAll("[role=menu] button")].map((e) => e.textContent)), await b.execute(() => [...document.querySelectorAll("[role=treeitem]")].map((e) => e.textContent).join("|")));
  const sp = await b.$("//button[@role='menuitem'][starts-with(.,'New special')]");
  check(await sp.isExisting(), "the front matter menu offers New special");
  await sp.click();
  await sleep(300);
  const pages = await b.execute(() => [...document.querySelectorAll("[role=menu] [role=menu] button")].map((e) => e.textContent));
  check(pages.includes("Dedication") && pages.includes("Epigraph"), `the list holds the special pages (${pages.length})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/round3-special.png"));
  await (await b.$("//div[@role='menu']//div[@role='menu']//button[.='Epigraph']")).click();
  await sleep(1000);
  const epi = await b.execute(() => [...document.querySelectorAll("[role=treeitem]")].map((e) => e.textContent).some((t) => t.startsWith("Epigraph")));
  check(epi, "choosing one adds the page");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
