// The scripts of the first screen are at most 200 kB compressed.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { CONSOLE, read } from "./files.mjs";

const LIMIT = 200_000;

const scripts = [...read("dist/index.html").matchAll(/(?:src|href)="\/(assets\/[^"]+\.js)"/g)].map((found) => found[1]);
const bytes = scripts.reduce((sum, path) => sum + gzipSync(readFileSync(join(CONSOLE, "dist", path)), { level: 9 }).length, 0);
if (scripts.length === 0 || bytes > LIMIT) {
  console.log(`failed size: ${bytes} bytes compressed in ${scripts.length} files, at most ${LIMIT}`);
  process.exitCode = 1;
} else console.log(`ok size: ${bytes} bytes compressed`);
