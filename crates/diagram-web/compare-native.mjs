// Compares the WASM module with the same code built natively: node crates/diagram-web/compare-native.mjs <folder with diagrams> <scratch folder>
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createEngine } from "./wasm-abi.js";

const [corpus, scratch] = process.argv.slice(2).map((argument) => path.resolve(argument));
fs.mkdirSync(scratch, { recursive: true });
const out = fs.mkdtempSync(path.join(scratch, "compare-"));
const isDiagram = (name) => /\.(puml|plantuml|pu|iuml|wsd|uml|dot|gv)$/i.test(name);
const files = fs.readdirSync(corpus, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile() && isDiagram(entry.name))
  .map((entry) => path.join(entry.parentPath, entry.name))
  .sort();
fs.writeFileSync(path.join(out, "list.txt"), files.join("\n"));
execFileSync("cargo", ["run", "--release", "-q", "-p", "diagram-web", "--example", "render_files", path.join(out, "list.txt"), out], {
  cwd: fileURLToPath(new URL("../..", import.meta.url)),
  stdio: "inherit",
});

const module = await WebAssembly.compile(fs.readFileSync(new URL("./pkg/diagram_web.wasm", import.meta.url)));
const start = async () => createEngine((await WebAssembly.instantiate(module, {})).exports);

function readNative(index) {
  const picture = path.join(out, `${index}.svg`);
  const ok = fs.existsSync(picture);
  return { ok, data: fs.readFileSync(ok ? picture : path.join(out, `${index}.err`), "utf8") };
}

// Rust writes no exponents
const NUMBER = /-?\d+(?:\.\d+)?/g;

/** The largest difference between two numbers of the pictures; Infinity when anything else differs. */
function measureDifference(one, other) {
  if (one.replace(NUMBER, "0") !== other.replace(NUMBER, "0")) return Infinity;
  const others = other.match(NUMBER);
  return (one.match(NUMBER) ?? []).reduce((most, number, index) => Math.max(most, Math.abs(number - others[index])), 0);
}

function compare(web, native) {
  if (web.ok !== native.ok) return "different";
  if (web.data === native.data) return web.ok ? "same picture" : "same error";
  // the two builds have their own sin, cos and the like, which can differ in the last digit
  return web.ok && measureDifference(web.data, native.data) < 0.001 ? "same but for rounding" : "different";
}

const counts = { "same picture": 0, "same but for rounding": 0, "same error": 0, different: 0, crashed: 0 };
const slowest = [];
let engine = await start();
for (const [index, file] of files.entries()) {
  const native = readNative(index);
  const begin = performance.now();
  let web;
  try {
    web = engine.render({ source: new TextDecoder().decode(fs.readFileSync(file)) });
  } catch (error) {
    counts.crashed += 1;
    console.log(`crashed: ${path.relative(corpus, file)}: ${error.message}`);
    engine = await start();
    continue;
  }
  slowest.push([performance.now() - begin, path.relative(corpus, file)]);
  const outcome = compare(web, native);
  counts[outcome] += 1;
  if (outcome === "different") console.log(`different: ${path.relative(corpus, file)}: ${web.ok ? "drawn" : web.data.slice(0, 120)} / ${native.ok ? "drawn" : native.data.slice(0, 120)}, by ${measureDifference(web.data, native.data)}`);
}
slowest.sort(([one], [other]) => other - one);
console.log(counts, `${(slowest.reduce((sum, [time]) => sum + time, 0) / 1000).toFixed(1)} s in WASM`);
for (const [time, file] of slowest.slice(0, 5)) console.log(`${time.toFixed(0)} ms ${file}`);
fs.rmSync(out, { recursive: true });
process.exitCode = counts.different + counts.crashed > 0 ? 1 : 0;
