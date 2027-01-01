// The texts of the console: its own catalog, and those that the programs of Ornis also say, read
// from the catalog of `ornis-catalog`. A new language is a new file in both, with no change of
// code (ENG-1.9).

/** The families of texts of the programs that the console may show. */
const SHOWN = [
  /^error\.(?:busy|service-down|last-administrator|confirmation-required|role-unknown|folder-refused|seals-unreachable|network-public|name-unresolved|devices-refused)\./,
  /^error\.(?:recovery-key|restore|backup)-/, /^notice\./, /^task\./, /^state\./, /^folder\./, /^restore\./, /^console\.(?:record|item)\./,
];

/** A text of TOML on one line: a basic string, whose escapes are those of JSON, or a literal one. */
const textOf = (written) => (written.startsWith("'") ? written.slice(1, -1) : JSON.parse(written));

/** Reads the one form of TOML that the catalog of the programs has: `"key" = "text"`. */
export function parseCatalog(text) {
  const entries = {};
  for (const [index, line] of text.split("\n").entries()) {
    if (line.trim() === "" || line.startsWith("#")) continue;
    const found = /^("(?:[^"\\]|\\.)*") = ("(?:[^"\\]|\\.)*"|'[^']*')$/.exec(line.trimEnd());
    if (!found) throw new Error(`line ${index + 1} of the catalog is not a key and its text`);
    entries[JSON.parse(found[1])] = textOf(found[2]);
  }
  return entries;
}

/** The texts of one language: those of the programs win over the same key of the console. */
export function merge(own, ofPrograms) {
  const shown = Object.entries(ofPrograms).filter(([key]) => SHOWN.some((family) => family.test(key)));
  return { ...own, ...Object.fromEntries(shown) };
}

/** The source of the generated module. */
export function moduleOf(languages) {
  const keys = [...new Set(Object.values(languages).flatMap((texts) => Object.keys(texts)))].sort();
  return [
    "// Generated from console/catalog/ and crates/ornis-catalog/catalog/. Do not edit.\n",
    `/** The keys of the catalog. */\nexport type TextKey =\n${keys.map((key) => `  | ${JSON.stringify(key)}`).join("\n")};\n`,
    `/** The texts of each language, by its two letters. */`,
    `export const CATALOG: Readonly<Record<string, Readonly<Record<string, string>>>> = ${JSON.stringify(languages, null, 1)};\n`,
  ].join("\n");
}
