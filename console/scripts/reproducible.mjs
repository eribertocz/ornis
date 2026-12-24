// Two builds of the same sources give the same bytes (ENG-1.7). They are made in memory.
import { createHash } from "node:crypto";
import { build } from "vite";
import { CONSOLE } from "./files.mjs";

async function digests() {
  const { output } = await build({ root: CONSOLE, logLevel: "error", build: { write: false } });
  return output.map((file) => `${createHash("sha256").update(file.type === "chunk" ? file.code : file.source).digest("hex")}  ${file.fileName}`).sort();
}

const [first, second] = [await digests(), await digests()];
const different = first.filter((line) => !second.includes(line));
if (different.length > 0 || first.length !== second.length) {
  console.log(`failed reproducible\n${different.join("\n")}`);
  process.exitCode = 1;
} else console.log(`ok reproducible: ${first.length} files`);
