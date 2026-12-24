// The notices of what the console brings to the browser of a person: their licences ask that the text
// goes with every copy. The build writes them in one file, and stops when a licence has no text.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { CONSOLE } from "./files.mjs";

/** What reaches the build as data or as a style, and not as a module: the icons and the typeface. */
const ALWAYS = ["@fontsource/inter", "lucide", "svelte"];
export const FILE = "licences.txt";

/** The package of a module, by its path; null for a file of the console. */
export const packageOf = (path) => /.*\/node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(path.replaceAll("\\", "/"))?.[1] ?? null;

/** The name, the version and the whole licence of a package. */
export function noticeOf(name, root = CONSOLE) {
  const folder = join(root, "node_modules", name);
  const file = existsSync(folder) ? readdirSync(folder).sort().find((one) => /^licen[cs]e/i.test(one)) : undefined;
  if (file === undefined) throw new Error(`${name} has no text of its licence`);
  const { version, license } = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
  const text = readFileSync(join(folder, file), "utf8").replaceAll("\r\n", "\n").trim();
  return `${name} ${version} (${license})\n\n${text}\n`;
}

/** The plugin of the build that writes the file. */
export const licences = {
  name: "licences",
  apply: "build",
  generateBundle(_, bundle) {
    const modules = Object.values(bundle).flatMap((file) => Object.keys(file.modules ?? {}));
    const names = new Set([...ALWAYS, ...modules.map(packageOf).filter((name) => name !== null)]);
    this.emitFile({ type: "asset", fileName: FILE, source: [...names].sort().map((name) => noticeOf(name)).join(`\n${"-".repeat(80)}\n\n`) });
  },
};
