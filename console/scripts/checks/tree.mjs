// The check `tree`: nothing that a program made is in the repository. An image is only one that the
// maintainer approved (EXP-7.3), and a folder that nobody named is a mistake.

/** What `console/` holds, besides what `.gitignore` names. */
const PLACES = new Set([
  ".gitignore", ".npmrc", "catalog", "index.html", "package-lock.json", "package.json", "playwright.config.mjs", "playwright.real.config.mjs",
  "scripts", "security-headers.json", "src", "tests", "tokens", "tsconfig.json", "vite.config.mjs",
]);
const REFERENCES = "tests/browser/references/";
const MADE = /\.(?:avif|gif|jpe?g|log|pdf|png|webm|webp|zip)$/i;

/** The names of the folders of a `.gitignore` that only names folders. */
export const ignoredFolders = (text) => text.split("\n").filter((line) => line !== "").map((line) => line.replace(/\/$/, ""));

/** What should not be there, by the paths of the files. */
export function treeProblems(paths) {
  const strange = new Set(paths.map((path) => path.split("/")[0]).filter((place) => !PLACES.has(place)));
  const made = paths.filter((path) => MADE.test(path) && !strange.has(path.split("/")[0]) && !(path.startsWith(REFERENCES) && path.endsWith(".png")));
  return [...[...strange].map((place) => `${place} has no place in console/`), ...made.map((path) => `${path} is made by a program`)];
}
