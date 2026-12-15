// Marketing and wiki screenshots of the demonstration project "The Salt Road", in several themes
// and languages:  node e2e/gallery.mjs [name-prefix]
// Needs the debug build (`npm run tauri build -- --debug --no-bundle`), tauri-driver and WebKitWebDriver.
// Writes PNGs to ../shots/gallery/ (git-ignored); scripts/publish-shots.sh turns them into the
// site's .webp files and the wiki's .png files.
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { remote } from "webdriverio";

const here = dirname(fileURLToPath(import.meta.url));
const app = resolve(here, "../../target/debug/portmanteau-desktop");
const out = resolve(here, "../../shots/gallery");
mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const clickText = async (b, selector, text) => {
  await b.execute((sel, t) => { [...document.querySelectorAll(sel)].find((e) => e.textContent.trim().startsWith(t))?.click(); }, selector, text);
  await sleep(700);
};
const scrollMain = (b, y) => b.execute((top) => { const m = document.querySelector("main"); const target = [...m.querySelectorAll("*")].find((e) => e.scrollHeight > e.clientHeight + 40 && getComputedStyle(e).overflowY !== "visible") ?? m; target.scrollTop = top; }, y);

const base = { PORTMANTEAU_PROJECT: "demo" };
const light = { PORTMANTEAU_THEME: "light" };
const SHOTS = [
  // The main tour, light theme (site tiles and wiki pages).
  { name: "write", env: { ...light, PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Chapter One" } },
  { name: "script", env: { ...light, PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Cold Harbor" } },
  { name: "corkboard", env: { ...light, PORTMANTEAU_VIEW: "corkboard" } },
  { name: "outline", env: { ...light, PORTMANTEAU_VIEW: "outline" } },
  { name: "research", env: { ...light, PORTMANTEAU_VIEW: "research" }, steps: async (b) => { await (await b.$("//*[contains(text(),'Interview · harbour')]")).click(); await sleep(1000); } },
  { name: "database", env: { ...light, PORTMANTEAU_VIEW: "database" }, steps: async (b) => { await clickText(b, "button, li, [role=button]", "Mara Venn"); await sleep(800); } },
  { name: "import", env: { ...light, PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Chapter One" }, steps: async (b) => {
    await clickText(b, "button", "File");
    await clickText(b, "button, [role=menuitem]", "Import");
    const field = await b.$("dialog[open] input[aria-label=File]");
    await field.setValue("/tmp/the-salt-road.docx");
    await b.keys("Enter");
    await sleep(1800);
  } },
  { name: "history", env: { ...light, PORTMANTEAU_VIEW: "history" } },
  { name: "project", env: { ...light, PORTMANTEAU_VIEW: "project" } },
  { name: "search", env: { ...light, PORTMANTEAU_VIEW: "search" } },
  { name: "compile", env: { ...light, PORTMANTEAU_VIEW: "compile" } },
  { name: "compile-layout", env: { ...light, PORTMANTEAU_VIEW: "compile" }, steps: async (b) => { await scrollMain(b, 700); await sleep(500); } },
  { name: "compile-styles", env: { ...light, PORTMANTEAU_VIEW: "compile" }, steps: async (b) => { await scrollMain(b, 5000); await sleep(500); } },
  { name: "paged", env: { ...light, PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Chapter One" }, steps: async (b) => { await clickText(b, "button", "Paged"); await sleep(2500); } },
  { name: "settings-0", env: { ...light, PORTMANTEAU_VIEW: "settings" } },
  { name: "settings-1", env: { ...light, PORTMANTEAU_VIEW: "settings" }, steps: async (b) => { await scrollMain(b, 700); await sleep(500); } },
  { name: "settings-2", env: { ...light, PORTMANTEAU_VIEW: "settings" }, steps: async (b) => { await clickText(b, "[role=tab]", "Appearance"); await sleep(800); } },
  // Themes: the same chapter, different looks.
  ...["dark", "colourful", "solarized-light", "nord", "dracula", "monokai", "cobalt", "monochrome"].map((id) => ({
    name: `theme-${id}`, env: { PORTMANTEAU_THEME: id, PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Chapter One" },
  })),
  { name: "theme-dark-corkboard", env: { PORTMANTEAU_THEME: "dark", PORTMANTEAU_VIEW: "corkboard" } },
  { name: "theme-nord-script", env: { PORTMANTEAU_THEME: "nord", PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Cold Harbor" } },
  // Languages: the interface in French and Spanish (the project itself stays as written).
  ...["fr", "es"].flatMap((lang) => [
    { name: `lang-${lang}-write`, env: { ...light, PORTMANTEAU_LANG: lang, PORTMANTEAU_VIEW: "write", PORTMANTEAU_DOC: "Chapter One" } },
    { name: `lang-${lang}-corkboard`, env: { ...light, PORTMANTEAU_LANG: lang, PORTMANTEAU_VIEW: "corkboard" } },
    { name: `lang-${lang}-compile`, env: { ...light, PORTMANTEAU_LANG: lang, PORTMANTEAU_VIEW: "compile" } },
  ]),
  // The welcome project a new writer sees first.
  { name: "welcome", env: { PORTMANTEAU_THEME: "light", PORTMANTEAU_PROJECT: "welcome" } },
];
const only = process.argv[2];

async function shoot({ name, env, steps }) {
  const driver = spawn("tauri-driver", [], { env: { ...process.env, PORTMANTEAU_SHOTS: "1", ...base, ...env }, stdio: "ignore" });
  try {
    await sleep(1500);
    const b = await remote({ hostname: "127.0.0.1", port: 4444, logLevel: "error", capabilities: { "tauri:options": { application: app } } });
    await b.waitUntil(async () => b.$("main").isExisting(), { timeout: 15000 });
    await sleep(2500);
    if (steps) await steps(b);
    await b.saveScreenshot(resolve(out, `${name}.png`));
    console.log(`saved ${name}.png`);
    await b.deleteSession();
  } catch (e) {
    console.error(`FAILED ${name}: ${e.message}`);
  } finally {
    driver.kill();
    await sleep(400);
  }
}

for (const shot of SHOTS) if (!only || shot.name.startsWith(only)) await shoot(shot);
