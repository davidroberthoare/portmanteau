// `npm run shots`: starts the debug app through tauri-driver (WebDriver), saves PNGs
// to ../shots/tauri/. Needs: cargo install tauri-driver, WebKitWebDriver, and
// `npm run tauri build -- --debug --no-bundle` done once. Reads PORTMANTEAU_* variables.
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { remote } from "webdriverio";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const out = resolve(here, "../../shots/tauri");
mkdirSync(out, { recursive: true });

// One scripted shot per screen; add a line when a screen exists.
const SHOTS = [
  { name: "write", env: { PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Chapter One" } },
  { name: "write-script", env: { PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Cold Harbor" } },
  { name: "corkboard", env: { PORTMANTEAU_VIEW: "corkboard" } },
  { name: "outline", env: { PORTMANTEAU_VIEW: "outline" } },
  { name: "research", env: { PORTMANTEAU_VIEW: "research" } },
  { name: "database", env: { PORTMANTEAU_VIEW: "database" } },
  { name: "history", env: { PORTMANTEAU_VIEW: "history" } },
  { name: "welcome", env: { PORTMANTEAU_PROJECT: "welcome" } },
];
const only = process.argv[2];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function shoot({ name, env }) {
  const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", ...env }, stdio: "inherit" });
  try {
    await sleep(1500);
    const browser = await remote({
      hostname: "127.0.0.1",
      port: 4444,
      logLevel: "error",
      capabilities: { "tauri:options": { application: app } },
    });
    await browser.waitUntil(async () => (await browser.$("main").isExisting()), { timeout: 15000 });
    await sleep(1500); // fonts and the first layout
    await browser.saveScreenshot(resolve(out, `${name}.png`));
    console.log(`saved ${name}.png`);
    await browser.deleteSession();
  } finally {
    driver.kill();
    await sleep(300);
  }
}

for (const shot of SHOTS) if (!only || only === shot.name) await shoot(shot);
