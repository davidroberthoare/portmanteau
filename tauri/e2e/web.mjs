// Browser tests of the web version (docs/web-build.md). Needs a built site and Chrome/Chromium with
// chromedriver:  scripts/build-web.sh <dir>;  node e2e/web.mjs <dir>
// It serves <dir> itself and drives a headless browser through the things the web version adds:
// the Rust core in a worker, saving in the browser, the list of projects, downloads, pictures.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, resolve } from "node:path";
import { remote } from "webdriverio";
import { mkdirSync as makeShots } from "node:fs";

const site = resolve(process.argv[2] ?? "dist-web");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".png": "image/png", ".ttf": "font/ttf" };
const server = createServer(async (req, res) => {
  try {
    let path = decodeURIComponent(new URL(req.url, "http://x").pathname);
    if (path.endsWith("/")) path += "index.html";
    const body = await readFile(join(site, path));
    res.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0, "127.0.0.1");
await new Promise((r) => server.once("listening", r));
const url = `http://127.0.0.1:${server.address().port}/`;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 240000).unref();
const driver = spawn(process.env.CHROMEDRIVER || "chromedriver", ["--port=9515"], { stdio: "ignore" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
let b;
try {
  await sleep(1500);
  const binary = process.env.CHROME_BIN || undefined;
  b = await remote({
    hostname: "127.0.0.1", port: 9515, logLevel: "error",
    capabilities: { browserName: "chrome", "goog:chromeOptions": { ...(binary ? { binary } : {}), args: ["--headless=new", "--no-sandbox", "--disable-gpu", "--window-size=1440,900"] } },
  });
  const text = () => b.execute(() => document.body.innerText);
  const click = async (label, tag = "button") => (await b.$(`//${tag}[starts-with(normalize-space(.),'${label}')]`)).click();
  const menu = async (label) => { await click("File"); await sleep(200); await click(label, "*[@role='menuitem']"); };
  const waitFor = (fn, what) => b.waitUntil(fn, { timeout: 30000, timeoutMsg: `timed out: ${what}` });
  // Captures what the page offers as downloads.
  const spy = () => b.execute(() => {
    window.__dl = [];
    const click = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function () {
      if (this.download) fetch(this.href).then((r) => r.arrayBuffer()).then((buf) => window.__dl.push({ name: this.download, size: buf.byteLength, head: String.fromCharCode(...new Uint8Array(buf).slice(0, 4)) }));
      return click.call(this);
    };
  });

  // 1. The core starts in the worker and opens the Welcome project.
  await b.url(url);
  await waitFor(async () => (await text()).includes("Start here"), "the Welcome project");
  await waitFor(async () => (await text()).includes("In this browser"), "the project shown as living in the browser");
  check(true, "the project is shown as living in the browser");

  // 2. Typing is kept in the browser: it is still there after a reload.
  await (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  const editor = await b.$("[contenteditable=true]", { strict: false });
  await editor.waitForExist({ timeout: 10000 });
  await editor.click();
  await b.keys(["Control", "End"]);
  await b.keys("Zebra-crossing marker.");
  await sleep(2500);
  await b.url(url);
  await waitFor(async () => (await text()).includes("Start here"), "the project after a reload");
  await (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  await waitFor(async () => (await text()).includes("Zebra-crossing marker."), "the typed text after a reload");
  check(true, "typed text survives a reload");

  // 3. Several projects: a new one is added, both are listed, the first can be opened again.
  await menu("New project");
  await (await b.$("dialog[open] input")).setValue("Second Book");
  await click("Create");
  await waitFor(async () => (await b.execute(() => document.title)).includes("Second Book"), "the new project to open");
  await sleep(1500);
  await menu("Projects in this browser");
  await waitFor(async () => (await b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "")).includes("Welcome to Portmanteau"), "the project list");
  const list = await b.execute(() => document.querySelector("dialog[open]").innerText);
  check(list.includes("Second Book") && list.includes("Welcome to Portmanteau"), "both projects are listed");
  await click("Open", "dialog[@open]//button");
  await waitFor(async () => (await b.execute(() => document.title)).includes("Welcome to Portmanteau"), "the first project to open again");
  await (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  await waitFor(async () => (await text()).includes("Zebra-crossing marker."), "its text");
  check(true, "the first project opens again with its text");

  // 4. Compile downloads a real PDF.
  await spy();
  await (await b.$("//nav//button[contains(.,'Compile')]")).click();
  await (await b.$("//button[normalize-space(.)='Compile PDF']")).click();
  await waitFor(async () => (await b.execute(() => window.__dl.length)) > 0, "the PDF download");
  const pdf = await b.execute(() => window.__dl[0]);
  check(pdf.head === "%PDF" && pdf.size > 5000, `compiling downloads a PDF (${pdf.size} bytes)`);

  // 5. A project zip downloads and opens again.
  await b.execute(() => { window.__dl.length = 0; });
  await menu("Export project as zip");
  await waitFor(async () => (await b.execute(() => window.__dl.length)) > 0, "the zip download");
  const zip = await b.execute(() => window.__dl[0]);
  check(zip.head.startsWith("PK") && zip.name.endsWith(".zip"), `the project exports as a zip (${zip.name})`);

  // 6. A picture can be placed in the text and drawn.
  await b.execute(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 40; canvas.height = 30;
    canvas.getContext("2d").fillRect(0, 0, 40, 30);
    window.__png = canvas.toDataURL("image/png");
    const click = HTMLInputElement.prototype.click;
    HTMLInputElement.prototype.click = function () {
      if (this.type !== "file") return click.call(this);
      fetch(window.__png).then((r) => r.blob()).then((blob) => {
        const dt = new DataTransfer();
        dt.items.add(new File([blob], "black.png", { type: "image/png" }));
        this.files = dt.files;
        this.dispatchEvent(new Event("change"));
      });
    };
  });
  await (await b.$("//nav//button[contains(.,'Write')]")).click();
  await (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  await (await b.$("[contenteditable=true]", { strict: false })).click();
  await (await b.$("button[aria-label='Insert image…']")).click();
  await click("Browse", "dialog[@open]//button");
  await sleep(500);
  await (await b.$("dialog[open] button[type=submit]")).click();
  await waitFor(async () => (await b.execute(() => document.querySelector("img.pm-picture")?.naturalWidth ?? 0)) === 40, "the picture to be drawn");
  check(true, "an inserted picture is drawn");
  check(await b.execute(() => !!document.querySelector(".pm-pic > .pm-anchor")), "a picture carries its anchor mark");
  // Dragging the picture onto another paragraph moves it there (HTML5 drag, played by hand).
  const pic = await b.$("img.pm-picture");
  await pic.click();
  const moved = await b.execute(() => {
    const wrap = document.querySelector(".pm-pic");
    const paragraphs = [...wrap.closest("[contenteditable=true]").querySelectorAll("p")].filter((p) => p.textContent.trim().length > 10 && !p.contains(wrap));
    const target = paragraphs[paragraphs.length - 1];
    if (!wrap || !target) return "no target";
    const seen = [];
    for (const t of ["dragstart", "dragover", "drop"]) document.addEventListener(t, (e) => setTimeout(() => seen.push(t + (e.defaultPrevented ? "!" : "")), 0), { once: true });
    const data = new DataTransfer();
    const at = target.getBoundingClientRect();
    const spot = { bubbles: true, cancelable: true, dataTransfer: data, clientX: at.left + 30, clientY: at.top + at.height / 2 };
    wrap.dispatchEvent(new DragEvent("dragstart", spot));
    target.dispatchEvent(new DragEvent("dragover", spot));
    target.dispatchEvent(new DragEvent("drop", spot));
    const pics = document.querySelectorAll(".pm-pic");
    return pics.length === 1 && pics[0].parentElement.textContent.trim().length > 10 ? "moved" : "not moved: " + JSON.stringify({ n: pics.length, parent: pics[0]?.parentElement?.textContent.slice(0, 30), seen, hit: document.elementFromPoint(spot.clientX, spot.clientY)?.tagName, vw: innerWidth + "x" + innerHeight, types: data.types, at: [at.left, at.top], target: target.textContent.slice(0, 20) });
  });
  check(moved === "moved", `a picture can be dragged into a paragraph (${moved})`);

  // 7. A beta-reader round: share a chapter, comment on it as the reader, bring the comment home.
  // Downloads are kept whole, and the next file picker is answered with one of them.
  await b.url(url);
  await waitFor(async () => (await text()).includes("Start here"), "the project again");
  await b.execute(() => {
    window.__files = [];
    const click = HTMLAnchorElement.prototype.click;
    HTMLAnchorElement.prototype.click = function () {
      if (this.download) {
        const name = this.download;
        fetch(this.href).then((r) => r.blob()).then((blob) => window.__files.push(new File([blob], name)));
      }
      return click.call(this);
    };
    const pick = HTMLInputElement.prototype.click;
    HTMLInputElement.prototype.click = function () {
      if (this.type !== "file") return pick.call(this);
      const file = window.__files.find((f) => f.name.endsWith(window.__want));
      setTimeout(() => {
        const dt = new DataTransfer();
        dt.items.add(file);
        this.files = dt.files;
        this.dispatchEvent(new Event("change"));
      }, 50);
    };
  });
  const files = (end) => b.execute((e) => window.__files.filter((f) => f.name.endsWith(e)).length, end);
  await (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  await menu("Share with someone");
  await (await b.$("dialog[open] input:not([type=checkbox]):not([type=radio])")).setValue("Sam");
  await click("Save the file", "dialog[@open]//button");
  await waitFor(async () => (await files(".zip")) === 1, "the copy for the reader");
  await b.execute(() => { window.__want = ".zip"; });
  await menu("Open project zip");
  await waitFor(async () => (await text()).includes("Copy for Sam"), "the reader's view");
  check(true, "the shared copy opens in the reader's view");
  await (await b.$("//nav//button[contains(.,'Sample chapter')]")).click();
  await (await b.$(".ProseMirror[contenteditable=false]")).waitForExist({ timeout: 10000 });
  await sleep(800);
  await (await b.$$(".ProseMirror p"))[0].doubleClick();
  await sleep(300);
  await click("Comment");
  await (await b.$("aside textarea")).setValue("From the browser");
  await click("Save", "aside//button");
  await waitFor(async () => (await b.execute(() => document.querySelectorAll(".ProseMirror .pm-comment").length)) > 0, "the reader's mark");
  check(true, "the reader can comment in the browser");
  await click("Send comments back");
  await waitFor(async () => (await files(".json")) === 1, "the comments file");
  check(true, "sending back downloads the comments file");
  await click("Projects in this browser");
  await waitFor(async () => (await b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "")).includes("Welcome to Portmanteau"), "the project list");
  // The author's project is the row without the reader's name.
  await (await b.$("//dialog[@open]//li[contains(.,'Welcome to Portmanteau') and not(contains(.,'(Sam)'))]//button[normalize-space(.)='Open']")).click();
  await waitFor(async () => !(await text()).includes("Copy for Sam"), "the author's project");
  await sleep(800);
  await b.execute(() => { window.__want = ".json"; });
  await menu("Open what someone");
  await waitFor(async () => (await text()).includes("From the browser"), "the comment in the author's project");
  check((await text()).includes("Sam"), "the author sees the comment under the reader's name");

  // 8. Shared edits: send a copy to work on, change it, bring the change home.
  const dialog = () => b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "");
  await menu("Share with someone");
  await (await b.$("dialog[open] input:not([type=checkbox]):not([type=radio])")).setValue("Kim");
  await (await b.$("//dialog[@open]//label[contains(.,'Edit (you choose')]")).click();
  await click("Save the file", "dialog[@open]//button");
  await waitFor(async () => (await files("-for-Kim.portmanteau.zip")) === 1, "the copy to edit");
  await b.execute(() => { window.__want = "-for-Kim.portmanteau.zip"; });
  await menu("Open project zip");
  await waitFor(async () => (await dialog()).includes("A copy for you to work on"), "the welcome to the copy");
  await click("Start", "dialog[@open]//button");
  await (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  await sleep(800);
  await (await b.$("//p[contains(.,'This is a sample chapter')]")).click();
  await b.keys(["End"]);
  await b.keys(" Kim was here.".split(""));
  await waitFor(async () => (await text()).includes("Kim was here."), "Kim's words");
  await sleep(1200);
  await click("Send changes back");
  await waitFor(async () => (await files("-changes-from-Kim.portmanteau.zip")) === 1, "the edited copy");
  check(true, "a copy to edit can be changed and sent back");
  await menu("Projects in this browser");
  await waitFor(async () => (await dialog()).includes("Welcome to Portmanteau"), "the project list");
  await (await b.$("//dialog[@open]//li[contains(.,'Welcome to Portmanteau') and not(contains(.,'(Sam)')) and not(contains(.,'(Kim)'))]//button[normalize-space(.)='Open']")).click();
  await waitFor(async () => !(await text()).includes("Send changes back"), "the author's project again");
  await sleep(800);
  check(!(await text()).includes("Kim was here."), "the author's text is untouched until they say so");
  await b.execute(() => { window.__want = "-changes-from-Kim.portmanteau.zip"; });
  await menu("Open what someone");
  await waitFor(async () => (await dialog()).includes("Changes from Kim"), "the list of changes");
  makeShots("../shots/tauri", { recursive: true }); // not there on a fresh checkout
  await b.saveScreenshot("../shots/tauri/web-changes.png");
  await click("Apply ticked changes", "dialog[@open]//button");
  await waitFor(async () => (await text()).includes("Kim was here."), "the change in the author's project");
  check(true, "the author applies the change");
} catch (e) {
  console.error(e);
  failed = true;
} finally {
  await b?.deleteSession().catch(() => {});
  driver.kill();
  server.close();
}
process.exit(failed ? 1 : 0);
