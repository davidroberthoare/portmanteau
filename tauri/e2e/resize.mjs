// Samples the width of the page editor for a second after switching to it, to catch the "slowly contracts" glitch.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 70000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "research" }, stdio: "inherit" });
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//button[text()='+ New note']")).waitForExist({ timeout: 15000 });
  await b.execute(() => {
    window.__w = [];
    const t0 = performance.now();
    const tick = () => {
      const q = (sel) => { const e = document.querySelector(sel); return e ? Math.round(e.getBoundingClientRect().width) : null; };
      window.__w.push([Math.round(performance.now() - t0), [q("main"), q("main > section"), q("main > section > div:last-child"), q("aside:first-of-type"), q("aside:last-of-type"), q("[class*=scroller]"), q(".ProseMirror[data-page]"), window.innerWidth, [...document.querySelectorAll("aside")].length, q("[class*=body]"), q("[class*=rail]")].join("/")]);
      if (performance.now() - t0 < 1500) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
    document.querySelector("ul li button").click();
  });
  await sleep(2000);
  const w = await b.execute(() => window.__w);
  const seen = [];
  for (const [t, k] of w) { if (!seen.length || seen[seen.length - 1][1] !== k) seen.push([t, k]); }
  console.log("main/section/right/binder/inspector/scroller/pm over time:", JSON.stringify(seen));
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(0);
