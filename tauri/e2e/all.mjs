// `npm run e2e`: every check in turn. One failing check no longer hides the ones after it.
import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const skip = new Set(["all.mjs", "shots.mjs", "dbg.mjs"]);
const order = ["typing", "script", "picture", "spelling", "find", "sizes", "binder", "research", "database", "search", "project", "stats", "compile", "desk", "import", "settings", "paged", "menus", "recovery", "mention", "split", "highlight", "a11y", "language"];
const all = readdirSync(here).filter((f) => f.endsWith(".mjs") && !skip.has(f)).map((f) => f.replace(/\.mjs$/, ""));
const files = [...order.filter((n) => all.includes(n)), ...all.filter((n) => !order.includes(n))];
const bad = [];
for (const name of files) {
  const run = spawnSync("node", [join(here, `${name}.mjs`)], { encoding: "utf8", timeout: 150000 });
  const out = `${run.stdout}${run.stderr}`;
  process.stdout.write(out.split("\n").filter((l) => /^(ok|FAIL)/.test(l)).join("\n") + "\n");
  if (run.status !== 0) { bad.push(name); console.log(`FAIL: ${name}.mjs exited with ${run.status}`); }
}
console.log(bad.length ? `FAILED: ${bad.join(", ")}` : "all e2e checks passed");
process.exit(bad.length ? 1 : 0);
