// `npm run e2e:picture`: a picture stored in the project shows in the editor through the
// `pm-asset` scheme (the browser decodes it), and a link opens its bar.
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { remote } from "webdriverio";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 60000).unref();
const dir = mkdtempSync(join(tmpdir(), "pm-pic-"));
const png = join(dir, "dot.png");
writeFileSync(png, Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAD0lEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==", "base64"));
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  await b.execute((folder, file) => {
    window.__answer = null;
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("project.save", { path: folder + "/book.portmanteau" })
      .then(() => call("image.add", { path: file, width: 100, alt_text: "a dot" }))
      .then((r) => call("document.list", {}).then((rows) => [r, rows]))
      .then(([r, rows]) => call("document.get", { id: rows.data.find((x) => x.title.startsWith("Chapter One")).id }).then((d) => [r, d]))
      .then(([r, d]) => {
        const content = d.data.content;
        content.paragraphs.push({ style_id: "body", content: [{ type: "image", ...r.data.image }] });
        return call("document.update", { id: d.data.id, content });
      })
      .then(() => { window.__answer = "done"; }, (e) => { window.__answer = "error: " + JSON.stringify(e); });
  }, dir, png);
  await b.waitUntil(async () => (await b.execute(() => window.__answer)) !== null, { timeout: 10000 });
  const answer = await b.execute(() => window.__answer);
  check(answer === "done", "picture stored and placed (" + answer + ")");
  // The write above bypasses the app's own bookkeeping; if its change event was missed, send it again.
  for (let i = 0; i < 4 && !(await b.execute(() => !!document.querySelector("img.pm-picture"))); i++) {
    await b.execute(() => {
      const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
      call("document.list", {}).then((rows) => call("document.get", { id: rows.data.find((x) => x.title.startsWith("Chapter One")).id }))
        .then((d) => call("document.update", { id: d.data.id, content: d.data.content, synopsis: d.data.synopsis + " " }));
    });
    await sleep(1500);
  }
  await sleep(500);
  const loaded = await b.execute(() => { const i = document.querySelector("img.pm-picture"); return i ? i.naturalWidth : -1; });
  check(loaded === 2, `the picture decoded through pm-asset (naturalWidth ${loaded})`);
  await (await b.$("img.pm-picture")).click();
  await sleep(300);
  const bar = await b.execute(() => !!document.querySelector("[role=group][aria-label=Picture]"));
  check(bar, "selecting the picture shows its bar");
  check(await b.execute(() => !!document.querySelector("[role=group][aria-label=Picture] input[aria-label='Space around it']")), "the picture bar has the space-around control");
  check(await b.execute(() => !!document.querySelector("select[aria-label=Format]")), "the inspector offers the document's format");
  check(await b.execute(() => document.querySelectorAll("[role=toolbar][aria-label=Formatting]").length >= 2), "the synopsis field has its own formatting buttons");
  await sleep(800);
  check(await b.execute(() => document.body.innerText.includes("Pictures in this document") && document.body.innerText.includes("a dot")), "the inspector lists the picture");
  check(await b.execute(() => /\d+ words/.test(document.querySelector("[aria-label='About this document']")?.innerText ?? "")), "the strip above the page shows the words");
  // The bar's controls reach the saved document; Remove picture takes it out.
  const pictureNow = () => b.execute(() => new Promise((ok) => {
    const call = (command, payload) => window.__TAURI_INTERNALS__.invoke("execute", { command, payload });
    call("document.list", {}).then((rows) => call("document.get", { id: rows.data.find((x) => x.title.startsWith("Chapter One")).id }))
      .then((d) => ok(d.data.content.paragraphs.flatMap((p) => p.content).find((i) => i.type === "image") ?? null));
  }));
  await (await b.$("//div[@aria-label='Picture']//label[contains(.,'Side')]//select")).selectByVisibleText("Right");
  const caption = await b.$("div[aria-label=Picture] input[aria-label=Caption]");
  await b.execute((e) => { e.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, "A small dot"); e.dispatchEvent(new Event("input", { bubbles: true })); e.blur(); }, caption);
  await b.waitUntil(async () => JSON.stringify(await pictureNow()).includes("A small dot"), { timeout: 8000 }).catch(() => {});
  const saved = JSON.stringify(await pictureNow());
  check(saved.includes("A small dot") && /right/i.test(saved), `the picture's side and caption are saved (${saved.slice(0, 160)})`);
  await (await b.$("img.pm-picture")).click();
  await (await b.$("//button[text()='Remove picture']")).click();
  await b.waitUntil(async () => (await pictureNow()) === null, { timeout: 8000 }).catch(() => {});
  check((await pictureNow()) === null, "Remove picture takes it out of the document");
  await b.deleteSession();
} finally {
  driver.kill();
}
process.exit(failed ? 1 : 0);
