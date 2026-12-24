// Runs every check of the console: one line per check, and the detail only of what fails.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { CONSOLE, filesBelow, read, readFromRepository } from "../files.mjs";
import { parseCatalog } from "../generate/texts.mjs";
import * as tokens from "../generate/tokens.mjs";
import { catalogProblems, sharedProblems, unusedKeys } from "./catalogs.mjs";
import { codeProblems } from "./code.mjs";
import { interfaceProblems } from "./interface.mjs";
import { literalProblems } from "./literals.mjs";
import { packageProblems, parseApproved } from "./packages.mjs";
import { sentenceProblems } from "./sentences.mjs";
import { ignoredFolders, treeProblems } from "./tree.mjs";

const PROGRAMS = "crates/ornis-catalog/catalog";
const sources = filesBelow("src", ".ts", ".svelte").filter((path) => !path.endsWith(".d.ts"));
const styles = filesBelow("src", ".css");
const own = Object.fromEntries(readdirSync(join(CONSOLE, "catalog")).sort().map((file) => [file.slice(0, 2), JSON.parse(read(`catalog/${file}`))]));
const ofPrograms = Object.fromEntries(Object.keys(own).map((code) => [code, parseCatalog(readFromRepository(`${PROGRAMS}/${code}.toml`))]));

const each = (paths, check) => paths.flatMap((path) => check(path, read(path)));

/** Every file of the console that the repository would take. */
function filesOfTree() {
  const ignored = new Set(ignoredFolders(read(".gitignore")));
  const entries = readdirSync(CONSOLE, { withFileTypes: true }).filter(({ name }) => !ignored.has(name));
  return entries.flatMap((entry) => (entry.isDirectory() ? filesBelow(entry.name, "") : [entry.name]));
}

const checks = {
  tree: () => treeProblems(filesOfTree()),
  tokens() {
    const source = JSON.parse(read("tokens/source.json"));
    const document = read(`tokens/${source.document}`);
    tokens.verify(document, source);
    const stylesheet = tokens.stylesheet(JSON.parse(document));
    return each([...styles, ...sources], (path, text) => literalProblems(path, text, stylesheet));
  },
  messages() {
    const written = sources.map(read).join("\n");
    return [
      ...each(sources, sentenceProblems),
      ...catalogProblems(own),
      ...Object.keys(own).flatMap((code) => sharedProblems(code, own[code], ofPrograms[code])),
      ...unusedKeys(Object.keys(own.en), written).map((key) => `${key} is in the catalog and nobody says it`),
    ];
  },
  code: () => each(sources, codeProblems),
  interface() {
    const document = JSON.parse(readFromRepository("crates/ornis-console/openapi.json"));
    const texts = new Set([...Object.keys(own.en), ...Object.keys(ofPrograms.en)]);
    return interfaceProblems(document, readFromRepository("spec/reference/codes.md"), texts);
  },
  packages: () => packageProblems(JSON.parse(read("package-lock.json")), parseApproved(readFromRepository("browser-dependencies.toml")).console ?? {}),
};

if (!existsSync(join(CONSOLE, "node_modules"))) throw new Error("run `npm ci` in console/ first");
let failed = false;
for (const [name, check] of Object.entries(checks)) {
  const found = check();
  failed ||= found.length > 0;
  console.log(found.length === 0 ? `ok ${name}` : `failed ${name}\n${found.map((one) => `  ${one}`).join("\n")}`);
}
if (failed) process.exitCode = 1;
