// Responsive check: at three window sizes, in every page, nothing sticks out past the window and the centre keeps room.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const app = resolve(dirname(fileURLToPath(import.meta.url)), "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 110000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_DOC: "Chapter One" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$(".ProseMirror[data-page]")).waitForExist({ timeout: 15000 });
  const rail = await b.execute(() => [...document.querySelectorAll("nav button, [class*=rail] button")].map((e) => e.textContent.trim()));
  for (const [w, h] of [[900, 600], [1280, 800], [1920, 1080]]) {
    await b.setWindowSize(w, h);
    await sleep(500);
    for (const name of rail) {
      await b.execute((n) => [...document.querySelectorAll("nav button, [class*=rail] button")].find((e) => e.textContent.trim() === n)?.click(), name);
      await sleep(250);
      const m = await b.execute(() => {
        const c = document.querySelector("main").getBoundingClientRect();
        return { inner: window.innerWidth, scroll: document.documentElement.scrollWidth, centre: Math.round(c.width) };
      });
      check(m.scroll <= m.inner && m.centre >= 380, `${w}x${h} ${name}: window ${m.inner}, content ${m.scroll}, centre ${m.centre}`);
    }
  }
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
