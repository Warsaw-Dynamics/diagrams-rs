// Puts the npm package together in npm/, which build.sh calls after the modules are built. `npm pack ./npm` packs it.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.join(here, "../..");
const target = path.join(here, "npm");
const manifest = JSON.parse(fs.readFileSync(path.join(here, "package.json"), "utf8"));

function readCrateVersion() {
  const workspace = fs.readFileSync(path.join(root, "Cargo.toml"), "utf8");
  return /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(workspace)?.[1];
}

if (readCrateVersion() !== manifest.version) {
  throw new Error(`package.json has version ${manifest.version}, the crates have ${readCrateVersion()}`);
}
fs.rmSync(target, { recursive: true, force: true });
fs.mkdirSync(target);
const names = manifest.files.map((name) => name.replace(/\/\*?[^/]*$/, (end) => (end === "/" || end.includes("*") ? "" : end)));
for (const name of names) {
  const isOfRepository = name.startsWith("LICENSE") || name.startsWith("THIRD-PARTY");
  fs.cpSync(path.join(isOfRepository ? root : here, name), path.join(target, name), { recursive: true });
}
fs.copyFileSync(path.join(here, "package.json"), path.join(target, "package.json"));
// the name of the package stands in package.json alone
const readme = fs.readFileSync(path.join(here, "package-readme.md"), "utf8");
fs.writeFileSync(path.join(target, "README.md"),
  readme.replaceAll("{{name}}", manifest.name).replaceAll("{{version}}", manifest.version));
