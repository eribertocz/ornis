// Writes `generated/`: the tokens as CSS, the client of the interface, the texts, the icons and the ink of the logo.
import { mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { CONSOLE, read, readFromRepository } from "./files.mjs";
import * as icons from "./generate/icons.mjs";
import * as client from "./generate/interface.mjs";
import * as logo from "./generate/logo.mjs";
import * as texts from "./generate/texts.mjs";
import * as tokens from "./generate/tokens.mjs";

const PROGRAMS = "crates/ornis-catalog/catalog";

/** The texts of each language that has a file in both catalogs. */
export function languages() {
  const codes = readdirSync(join(CONSOLE, "catalog")).filter((name) => /^[a-z]{2}\.json$/.test(name)).sort();
  return Object.fromEntries(
    codes.map((file) => {
      const code = file.slice(0, 2);
      const own = JSON.parse(read(`catalog/${file}`));
      return [code, texts.merge(own, texts.parseCatalog(readFromRepository(`${PROGRAMS}/${code}.toml`)))];
    }),
  );
}

function main() {
  const source = JSON.parse(read("tokens/source.json"));
  const document = read(`tokens/${source.document}`);
  tokens.verify(document, source);
  const files = {
    "tokens.css": tokens.stylesheet(JSON.parse(document)),
    "interface.ts": client.moduleOf(JSON.parse(readFromRepository("crates/ornis-console/openapi.json"))),
    "texts.ts": texts.moduleOf(languages()),
    "icons.ts": icons.moduleOf(),
    "logo.ts": logo.moduleOf(),
  };
  mkdirSync(join(CONSOLE, "generated"), { recursive: true });
  for (const [name, content] of Object.entries(files)) {
    writeFileSync(join(CONSOLE, "generated", name), content);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
