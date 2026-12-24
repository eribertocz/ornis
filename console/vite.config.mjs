// The build of the console: the same sources give the same bytes (ENG-1.7), every file is a file
// of its own so that a strict content security policy holds, and nothing comes from elsewhere.
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import { read } from "./scripts/files.mjs";
import { mediaConditions } from "./scripts/generate/tokens.mjs";

const conditions = mediaConditions(JSON.parse(read("tokens/ceyx.design_tokens.json")));

/** Writes the breakpoint tokens where `@media` names them. */
const breakpoints = {
  name: "breakpoint-tokens",
  enforce: "pre",
  transform(code, identifier) {
    if (!identifier.endsWith(".css")) return null;
    return code.replaceAll(/\(--(?:from|below)-[a-z]+\)/g, (name) => {
      const condition = conditions[name];
      if (condition === undefined) throw new Error(`${identifier}: ${name} is not a breakpoint token`);
      return condition;
    });
  },
};

export default defineConfig({
  plugins: [breakpoints, svelte({ compilerOptions: { runes: true } })],
  build: {
    target: ["chrome120", "firefox121", "safari17.4"],
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    reportCompressedSize: false,
  },
  test: { include: ["tests/unit/**/*.test.ts"] },
});
