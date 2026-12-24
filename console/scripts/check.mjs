// Every check of the console (`npm run check`): one line for each, and the detail only of what fails.
import { spawnSync } from "node:child_process";
import { CONSOLE } from "./files.mjs";

const PARTS = {
  generate: ["node", "scripts/generate.mjs"],
  "tests of the checks": ["node", "--test", "scripts/checks/checks.test.mjs"],
  checks: ["node", "scripts/checks/all.mjs"],
  "types of the screens": ["node", "scripts/screens-as-types.mjs"],
  types: ["node_modules/.bin/tsc", "--noEmit"],
  unit: ["node_modules/.bin/vitest", "run"],
  build: ["node_modules/.bin/vite", "build", "--logLevel", "warn"],
  size: ["node", "scripts/size.mjs"],
  reproducible: ["node", "scripts/reproducible.mjs"],
};

for (const [name, [program, ...parameters]] of Object.entries(PARTS)) {
  const { status, stdout, stderr } = spawnSync(program, parameters, { cwd: CONSOLE, encoding: "utf8" });
  console.log(status === 0 ? `ok ${name}` : `failed ${name}\n${stdout}${stderr}`);
  if (status !== 0) process.exitCode = 1;
}
