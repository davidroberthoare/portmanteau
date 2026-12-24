// How the window copes with a very large project. Not part of `npm run e2e`: it needs a project
// made first (docs/stress-testing.md) and prints timings instead of passing or failing.
//
//   STRESS_PROJECT=/tmp/big.portmanteau node e2e/stress.mjs
//
// Uses the release build if there is one (STRESS_APP names another). Nothing is saved to the
// project, and settings and safety copies go to a throwaway folder.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const release = resolve(here, "../../target/release/portmanteau-desktop");
const app = process.env.STRESS_APP ?? (existsSync(release) ? release : resolve(here, "../../target/debug/portmanteau-desktop"));
const project = process.env.STRESS_PROJECT;
const chapter = process.env.STRESS_DOC ?? "Chapter 50";
if (!project) { console.error("Set STRESS_PROJECT to a folder made by the stress generator."); process.exit(1); }

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 600000).unref();
const report = (what, value) => console.log(`${what.padEnd(52)} ${value}`);
const ms = (n) => `${Math.round(n)} ms`;

const home = mkdtempSync(join(tmpdir(), "portmanteau-stress-"));
const env = { ...process.env, XDG_CONFIG_HOME: home, XDG_DATA_HOME: home, XDG_CACHE_HOME: home,
  PORTMANTEAU_SHOTS: "1", PORTMANTEAU_PROJECT: resolve(project), PORTMANTEAU_DOC: chapter };
const driver = spawn("tauri-driver", [], { env, stdio: "ignore" });

/** Resident memory of the app and its web view, in MB (Linux). */
function memory() {
  let total = 0;
  for (const pid of readdirSync("/proc").filter((n) => /^\d+$/.test(n))) {
    try {
      const environ = readFileSync(`/proc/${pid}/environ`, "utf8");
      if (!environ.includes(`XDG_CONFIG_HOME=${home}`)) continue;
      const name = readFileSync(`/proc/${pid}/comm`, "utf8").trim();
      if (!/portmanteau|WebKit(Web|Network)/.test(name)) continue;
      total += Number(/VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${pid}/status`, "utf8"))?.[1] ?? 0) / 1024;
    } catch { /* the process ended, or is not ours */ }
  }
  return `${Math.round(total)} MB`;
}

try {
  await sleep(1500);
  const started = Date.now();
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", connectionRetryTimeout: 180000, capabilities: { "tauri:options": { application: app } } });
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 180000 });
  report("Build", app.includes("/release/") ? "release" : "debug (slower than what you would ship)");
  report("Start to text on screen", ms(Date.now() - started));
  await sleep(5000);
  report("Memory after opening", memory());

  // Keystroke to the next painted frame.
  await b.execute(() => {
    window.__lag = [];
    addEventListener("keydown", () => { const t = performance.now(); requestAnimationFrame(() => setTimeout(() => window.__lag.push(performance.now() - t))); }, true);
  });
  await (await b.$(".ProseMirror[data-page]")).click();
  await b.keys(["Control", "End"]);
  await sleep(1000);
  await b.execute(() => { window.__lag = []; });
  for (const key of " lorem ipsum dolor sit amet consectetur") { await b.keys(key); await sleep(40); }
  const lag = (await b.execute(() => window.__lag)).sort((x, y) => x - y);
  report("Typing: keystroke to screen, typical / worst", `${ms(lag[lag.length >> 1])} / ${ms(lag[lag.length - 1])}`);

  // After the typing pause the chapter is saved and the window reloads; ask a trivial question
  // over and over and see how long the core keeps us waiting.
  await b.execute(() => {
    window.__busy = null;
    const end = performance.now() + 6000;
    let worst = 0;
    const ask = () => {
      const t = performance.now();
      window.__TAURI_INTERNALS__.invoke("execute", { command: "project.checkpoints", payload: {} }).then(() => {
        worst = Math.max(worst, performance.now() - t);
        if (performance.now() < end) setTimeout(ask, 50);
        else window.__busy = worst;
      });
    };
    ask();
  });
  await b.waitUntil(async () => (await b.execute(() => window.__busy)) !== null, { timeout: 120000 });
  report("After a typing pause: program busy for up to", ms(await b.execute(() => window.__busy)));

  // The safety copy, which the window asks for every two minutes while there are unsaved changes.
  await b.execute(() => {
    window.__copy = null;
    const t = performance.now();
    window.__TAURI_INTERNALS__.invoke("recovery_keep").then(() => { window.__copy = performance.now() - t; }, (e) => { window.__copy = String(e); });
  });
  await b.waitUntil(async () => (await b.execute(() => window.__copy)) !== null, { timeout: 180000 });
  const copy = await b.execute(() => window.__copy);
  report("Safety copy of the unsaved project", typeof copy === "number" ? ms(copy) : copy);

  // Each page: time from the click until the screen stops changing.
  const settle = async (label, selector) => {
    const found = await b.execute((selector) => {
      const target = [...document.querySelectorAll(selector.css)].find((e) => !selector.text || e.textContent.includes(selector.text));
      if (!target) return false;
      window.__settle = null;
      const t = performance.now();
      let last = t;
      const watch = new MutationObserver(() => { last = performance.now(); });
      watch.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
      target.click();
      const check = () => {
        if (performance.now() - last < 2500 && performance.now() - t < 120000) return void setTimeout(check, 100);
        watch.disconnect();
        window.__settle = last - t;
      };
      setTimeout(check, 100);
      return true;
    }, selector);
    if (!found) return report(label, "not found");
    await b.waitUntil(async () => (await b.execute(() => window.__settle)) !== null, { timeout: 180000 });
    report(label, ms(await b.execute(() => window.__settle)));
  };
  await settle("Open another chapter", { css: "[role=treeitem]", text: "Chapter 2" });
  for (const page of ["Corkboard", "Outline", "Research", "Database", "Search", "Versions", "Compile", "Write"])
    await settle(`Show the ${page} page`, { css: `nav button[title='${page}']` });
  report("Memory after visiting every page", memory());
  const shot = resolve(here, "../../shots/tauri/stress.png");
  mkdirSync(dirname(shot), { recursive: true });
  await b.saveScreenshot(shot);
  await b.deleteSession();
} finally {
  driver.kill();
  await sleep(500);
  rmSync(home, { recursive: true, force: true });
}
