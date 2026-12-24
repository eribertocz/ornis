// Paths and small helpers that every script of the console shares.
import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

/** The folder `console/`. */
export const CONSOLE = fileURLToPath(new URL("..", import.meta.url));

/** The folder of the repository. */
export const REPOSITORY = fileURLToPath(new URL("../..", import.meta.url));

/** The text of a file of the console. */
export const read = (path) => readFileSync(join(CONSOLE, path), "utf8");

/** The text of a file of the repository. */
export const readFromRepository = (path) => readFileSync(join(REPOSITORY, path), "utf8");

/** Every file below a folder of the console whose name ends as asked, in byte order. */
export function filesBelow(folder, ...endings) {
  return readdirSync(join(CONSOLE, folder), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && endings.some((ending) => entry.name.endsWith(ending)))
    .map((entry) => relative(CONSOLE, join(entry.parentPath, entry.name)).replaceAll("\\", "/"))
    .sort((a, b) => (a < b ? -1 : 1));
}
