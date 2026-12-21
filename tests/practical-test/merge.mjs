// Merges the results of every cell of the job into `practical-test-results.json` (PRT-5.1).
// Usage: node merge.mjs <output> <results>...

import { readFileSync, writeFileSync } from "node:fs";
import { resultsText } from "./lib/results.mjs";

const [output, ...inputs] = process.argv.slice(2);
if (!output || inputs.length === 0) {
  process.stderr.write("usage: node merge.mjs <output> <results>...\n");
  process.exit(2);
}
const rows = inputs.flatMap((input) => JSON.parse(readFileSync(input, "utf8")));
writeFileSync(output, resultsText(rows));
