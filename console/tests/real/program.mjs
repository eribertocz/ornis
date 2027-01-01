// The path of the program `browser_console`, from what `cargo test --no-run --message-format=json` says.
import { createInterface } from "node:readline";

for await (const line of createInterface({ input: process.stdin })) {
  const said = line.startsWith("{") ? JSON.parse(line) : {};
  if (said.executable && said.target.name === "browser_console") console.log(said.executable);
}
