// Settings: tabs, a theme repaints the window, the inspector can be hidden, a style value is saved.
import { spawn } from "node:child_process";
import { remote } from "webdriverio";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.error("FAIL: timed out"); process.exit(1); }, 80000).unref();
const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", PORTMANTEAU_VIEW: "settings" }, stdio: "inherit" });
let failed = false;
const check = (ok, what) => { console.log(`${ok ? "ok" : "FAIL"}: ${what}`); if (!ok) failed = true; };
try {
  await sleep(1500);
  const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
  await (await b.$("//h1[text()='Settings']")).waitForExist({ timeout: 15000 });
  await b.saveScreenshot(resolve(here, "../../shots/tauri/settings.png"));
  const asides = () => b.execute(() => document.querySelectorAll("aside").length);
  const before = await asides();
  await (await b.$("//label[contains(.,'Show the inspector')]//input")).click();
  await sleep(600);
  check((await asides()) === before - 1, `hiding the inspector removes its panel (${before} -> ${await asides()})`);
  await (await b.$("//button[@role='tab'][text()='Appearance']")).click();
  const bg = () => b.execute(() => getComputedStyle(document.documentElement).getPropertyValue("--bg").trim());
  const light = await bg();
  await (await b.$("//button[@role='radio'][starts-with(.,'Dark')]")).click();
  await sleep(600);
  const dark = await bg();
  check(dark !== light && dark.startsWith("#"), `Dark repaints the window (${light} -> ${dark})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/settings-dark.png"));
  await (await b.$("//button[@role='tab'][text()='Styles']")).click();
  const size = await b.$("input[type=number][aria-label='Size']");
  await size.waitForExist({ timeout: 8000 });
  await size.setValue("13.5");
  await b.execute(() => document.activeElement?.blur());
  await sleep(800);
  const now = await b.execute(() => document.querySelector("input[type=number][aria-label='Size']").value);
  check(now === "13.5", `the body size is saved (${now})`);
  await b.saveScreenshot(resolve(here, "../../shots/tauri/settings-styles.png"));
  await (await b.$("//button[text()='Save as defaults']")).click();
  await sleep(500);
  check((await b.execute(() => document.body.innerText)).includes("Defaults saved"), "Save as defaults answers 'Defaults saved'");
  await (await b.$("//button[text()='Apply defaults to this project']")).click();
  await sleep(800);
  check((await b.execute(() => document.body.innerText)).includes("Defaults applied"), "Apply defaults answers 'Defaults applied'");
  await b.deleteSession();
} finally { driver.kill(); }
process.exit(failed ? 1 : 0);
