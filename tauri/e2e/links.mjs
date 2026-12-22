// Sharing by link, end to end, against a real relay on this computer: PHP's built-in server
// runs relay/relay.php beside the built web app. Needs a built site, PHP and chromedriver:
//   scripts/build-web.sh <dir>;  node e2e/links.mjs <dir>
// <dir> gets relay.php and a test config written into it; use a throwaway folder.
import { spawn } from "node:child_process";
import { copyFile, readdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { remote } from "webdriverio";
import { mkdirSync as makeShots } from "node:fs";

const here = dirname(fileURLToPath(import.meta.url));
const site = resolve(process.argv[2] ?? "dist-web");
const key = "test-key-only-for-this-run";
const port = 8791;
const url = `http://127.0.0.1:${port}/`;
await copyFile(resolve(here, "../../relay/relay.php"), join(site, "relay.php"));
await writeFile(join(site, "relay-config.php"), `<?php return ['key' => '${key}'];\n`);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 240000).unref();
const php = spawn("php", ["-d", "post_max_size=30M", "-S", `127.0.0.1:${port}`, "-t", site], { stdio: "ignore" });
const driver = spawn(process.env.CHROMEDRIVER || "chromedriver", ["--port=9516"], { stdio: "ignore" });
process.on("exit", () => { php.kill(); driver.kill(); });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };

const open = () => remote({
  hostname: "127.0.0.1", port: 9516, logLevel: "error",
  capabilities: { browserName: "chrome", "goog:chromeOptions": { args: ["--headless=new", "--no-sandbox", "--disable-gpu", "--window-size=1440,900"] } },
});

/** A writer or a reader at their own browser, with its own storage. */
async function person() {
  const b = await open();
  const text = () => b.execute(() => document.body.innerText);
  const dialog = () => b.execute(() => document.querySelector("dialog[open]")?.innerText ?? "");
  const click = async (label, tag = "button") => (await b.$(`//${tag}[starts-with(normalize-space(.),'${label}')]`)).click();
  const inDialog = async (label) => (await b.$(`//dialog[@open]//button[starts-with(normalize-space(.),'${label}')]`)).click();
  const choose = async (label) => (await b.$(`//dialog[@open]//label[starts-with(normalize-space(.),'${label}')]`)).click();
  const menu = async (label) => { await click("File"); await sleep(200); await click(label, "*[@role='menuitem']"); };
  const waitFor = (fn, what) => b.waitUntil(fn, { timeout: 30000, timeoutMsg: `timed out: ${what}` });
  const chapter = async () => (await b.$("//*[@role='treeitem'][contains(.,'Sample chapter')]")).click();
  return { b, text, dialog, click, inDialog, choose, menu, waitFor, chapter };
}

/** Shares the open project by link and returns the link. */
async function share(author, name, edit) {
  await author.menu("Share with someone");
  await (await author.b.$("dialog[open] input:not([type=checkbox]):not([type=radio])")).setValue(name);
  if (edit) await author.choose("Edit (you choose");
  await author.choose("As a link");
  const server = await author.b.$("//dialog[@open]//label[contains(.,'Server address')]//input");
  if (await server.isExisting()) {
    await server.setValue(url);
    await (await author.b.$("dialog[open] input[type=password]")).setValue(key);
  }
  await author.inDialog("Make the link");
  await author.waitFor(async () => (await author.dialog()).includes(`Link for ${name}`), "the link");
  const link = await author.b.execute(() => document.querySelector("dialog[open] input").value);
  await author.inDialog("Close");
  return link;
}

let author, reader, editor;
try {
  await sleep(1500);
  // What the relay must refuse.
  const ask = async (query, init) => (await fetch(`${url}relay.php?${query}`, init)).status;
  const post = (headers = {}) => ({ method: "POST", headers: { "Content-Type": "application/octet-stream", ...headers }, body: "x" });
  check((await ask("a=create&days=1", post({ "X-Share-Key": "wrong" }))) === 403, "a wrong key cannot put files there");
  check((await ask("a=get&id=../../relay-config.php")) === 400, "a made-up name reaches no file");
  const made = await (await fetch(`${url}relay.php?a=create&days=1`, post({ "X-Share-Key": key }))).json();
  check((await ask(`a=replies&id=${made.id}`)) === 403, "replies need the maker's token");
  check((await ask(`a=delete&id=${made.id}`, post({ "X-Owner-Token": "guess" }))) === 403, "only the maker can stop a link");
  check((await ask(`a=delete&id=${made.id}`, post({ "X-Owner-Token": made.token }))) === 200 && (await ask(`a=get&id=${made.id}`)) === 404, "the maker can");
  author = await person();
  await author.b.url(url);
  await author.waitFor(async () => (await author.text()).includes("Start here"), "the author's project");
  await author.chapter();

  const held = async () => (await readdir(join(site, "relay-data")).catch(() => [])).filter((n) => n !== ".htaccess").length;
  const before = await held();
  const link = await share(author, "Sam", false);
  check(link.startsWith(`${url}index.html#share=`), "a link is made");
  check((await held()) === before + 1, "the server holds the encrypted copy");

  reader = await person();
  await reader.b.url(link);
  await reader.waitFor(async () => (await reader.text()).includes("Copy for Sam"), "the reader's view");
  check(true, "the link opens the reader's view");
  check(!(await reader.b.getUrl()).includes("share="), "the key leaves the address bar");
  await (await reader.b.$("//nav//button[contains(.,'Sample chapter')]")).click();
  await (await reader.b.$(".ProseMirror[contenteditable=false]")).waitForExist({ timeout: 10000 });
  await sleep(800);
  await (await reader.b.$$(".ProseMirror p"))[0].doubleClick();
  await sleep(300);
  await reader.click("Comment");
  await (await reader.b.$("aside textarea")).setValue("Sent by link");
  await (await reader.b.$("//aside//button[starts-with(normalize-space(.),'Save')]")).click();
  await reader.waitFor(async () => (await reader.b.execute(() => document.querySelectorAll(".ProseMirror .pm-comment").length)) > 0, "the reader's mark");
  await reader.click("Send comments back");
  await reader.waitFor(async () => (await reader.text()).includes("Sent to"), "the reply to be sent");
  check(true, "comments go back with one click");

  await author.menu("Shared links");
  await author.waitFor(async () => (await author.dialog()).includes("Something new has come back"), "the reply to show");
  makeShots("../shots/tauri", { recursive: true }); // not there on a fresh checkout
  await author.b.saveScreenshot("../shots/tauri/web-links.png");
  await author.inDialog("Open what they sent");
  await author.waitFor(async () => (await author.text()).includes("Sent by link"), "the comment at home");
  check(true, "the author opens the comments from the list of links");

  // A copy to edit, and the notice when the project is next opened.
  const toEdit = await share(author, "Kim", true);
  editor = await person();
  await editor.b.url(toEdit);
  await editor.waitFor(async () => (await editor.dialog()).includes("A copy for you to work on"), "the welcome to the copy");
  await editor.inDialog("Start");
  await editor.chapter();
  await sleep(800);
  await (await editor.b.$("//p[contains(.,'This is a sample chapter')]")).click();
  await editor.b.keys(["End"]);
  await editor.b.keys(" Kim was here.".split(""));
  await sleep(1500);
  await editor.click("Send changes back");
  await editor.waitFor(async () => (await editor.text()).includes("Sent to"), "the changes to be sent");

  await author.b.url(url);
  await author.waitFor(async () => (await author.text()).includes("Kim sent something back"), "the notice on opening");
  check(true, "opening the project says something came back");
  await (await author.b.$("//*[@role='log']//button[normalize-space(.)='Open']")).click();
  await author.waitFor(async () => (await author.dialog()).includes("Changes from Kim"), "the changes");
  await author.inDialog("Apply ticked changes");
  await author.chapter();
  await author.waitFor(async () => (await author.text()).includes("Kim was here."), "the change at home");
  check(true, "the author applies changes that came by link");

  // "Working on": the author is told which chapter Kim is on.
  await editor.chapter();
  await sleep(3500);
  await author.b.url(url);
  await author.waitFor(async () => (await author.text()).includes("Start here"), "the author again");
  await author.chapter();
  await author.waitFor(async () => /Kim (is|was) on/.test(await author.text()), "Kim's chapter in the footer");
  check(true, "the author sees which chapter Kim is on");

  // A newer version behind the same link reaches the co-writer.
  await (await author.b.$("//p[contains(.,'This is a sample chapter')]")).click();
  await author.b.keys(["End"]);
  await author.b.keys(" Second draft.".split(""));
  await sleep(1500);
  await author.menu("Shared links");
  const latest = await author.b.$("//dialog[@open]//li[contains(.,'Kim')]//button[normalize-space(.)='Send the latest version']");
  await latest.waitForEnabled({ timeout: 10000 });
  await latest.click();
  await sleep(2000);
  await author.waitFor(async () => (await author.text()).includes("now has the latest version"), "the newer version to be sent");
  await author.inDialog("Close");
  await editor.b.url(toEdit);
  await editor.waitFor(async () => (await editor.dialog()).includes("A newer version is ready"), "the offer of the newer version");
  await editor.inDialog("Get the new version");
  await editor.waitFor(async () => (await editor.dialog()).includes("A copy for you to work on"), "the new copy");
  await editor.inDialog("Start");
  await editor.chapter();
  await editor.waitFor(async () => (await editor.text()).includes("Second draft."), "the author's newer words");
  check(true, "a co-writer gets the newer version through the same link");

  // Stopping ends the link for everyone.
  await author.menu("Shared links");
  author.b.on("dialog", (d) => void d.accept());
  await (await author.b.$("//dialog[@open]//li[contains(.,'Sam')]//button[normalize-space(.)='Stop sharing']")).click();
  await sleep(500);
  await author.waitFor(async () => !(await author.dialog()).includes("Sam"), "Sam's link to go");
  await author.inDialog("Close");
  const late = await person();
  await late.b.url(link);
  await late.waitFor(async () => (await late.text()).includes("That link has expired or sharing was stopped"), "the stopped link to say so");
  check(true, "a stopped link no longer opens");
  await late.b.deleteSession();
} catch (e) {
  console.error(e);
  failed = true;
} finally {
  for (const p of [author, reader, editor]) await p?.b.deleteSession().catch(() => {});
  php.kill();
  driver.kill();
}
process.exit(failed ? 1 : 0);
