// The check `dependencies` of the console (ENG-1.5, ENG-1.11, TEC-4.1): every package of the lock is
// in `browser-dependencies.toml` with its exact version and its licence, brought by a package that
// TEC-1 names, and nothing else is there.

const LOCK = "console/package-lock.json";
const SHIPPED = new Set(["MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Unicode-3.0", "Zlib", "OFL-1.1", "(MIT OR Apache-2.0)"]);
const TOOLS = new Set([...SHIPPED, "MPL-2.0", "LGPL-2.1"]);
/** The packages that TEC-1 names, and whether a part of them reaches the browser of a person. */
const APPROVED = {
  svelte: true,
  lucide: true,
  "@fontsource/inter": true,
  qr: true,
  vite: false,
  "@sveltejs/vite-plugin-svelte": false,
  typescript: false,
  vitest: false,
  "axe-core": false,
  "@playwright/test": false,
};

/** Reads the tables `[packages."<name>"]` and `[console."<name>"]` of the approved list. */
export function parseApproved(text) {
  const tables = {};
  let table = null;
  for (const line of text.split("\n")) {
    const heading = /^\[(packages|console)\.(?:"([^"]+)"|([\w-]+))\]$/.exec(line);
    const pair = /^(\w+) = "([^"]*)"$/.exec(line);
    if (heading) {
      table = {};
      tables[heading[1]] ??= {};
      tables[heading[1]][heading[2] ?? heading[3]] = table;
    } else if (pair && table) table[pair[1]] = pair[2];
    else if (line.trim() !== "" && !line.startsWith("#")) throw new Error(`browser-dependencies.toml: ${line}`);
  }
  return tables;
}

/** The name of a package in the list: its place in the lock, which also tells two versions apart. */
const placeOf = (path) => path.slice("node_modules/".length);

/** The packages that a person's browser may receive: the shipped ones and all that they bring. */
function shippedPackages(packages) {
  const reached = new Set();
  const visit = (name) => {
    if (reached.has(name)) return;
    reached.add(name);
    Object.keys(packages[`node_modules/${name}`]?.dependencies ?? {}).forEach(visit);
  };
  Object.keys(APPROVED).filter((name) => APPROVED[name]).forEach(visit);
  return reached;
}

/** What differs between the lock and the approved list. */
export function packageProblems(lock, approved) {
  const { "": root, ...packages } = lock.packages;
  const shipped = shippedPackages(packages);
  const direct = Object.keys({ ...root.dependencies, ...root.devDependencies });
  const found = direct.filter((name) => !Object.hasOwn(APPROVED, name)).map((name) => `${name} is not named by TEC-1`);
  const seen = new Set();
  for (const [path, entry] of Object.entries(packages)) {
    const name = placeOf(path);
    seen.add(name);
    const known = approved[name];
    const allowed = shipped.has(name) ? SHIPPED : TOOLS;
    if (!known) found.push(`${name} ${entry.version} (${entry.license}) is not in browser-dependencies.toml`);
    else if (known.version !== entry.version) found.push(`${name} is ${entry.version} in the lock and ${known.version} in the list`);
    else if (known.licence !== entry.license) found.push(`${name} is ${entry.license} in the lock and ${known.licence} in the list`);
    if (!allowed.has(entry.license)) found.push(`${name} has the licence ${entry.license}`);
    if (!entry.integrity || !entry.resolved?.startsWith("https://registry.npmjs.org/")) found.push(`${name} has no checksum, or comes from elsewhere`);
  }
  return [...found, ...Object.keys(approved).filter((name) => !seen.has(name)).map((name) => `${name} is in the list and not in ${LOCK}`)];
}
