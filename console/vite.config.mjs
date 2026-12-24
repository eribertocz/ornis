// The build of the console: the same sources give the same bytes (ENG-1.7), every file is a file
// of its own so that a strict content security policy holds, and nothing comes from elsewhere.
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { read } from "./scripts/files.mjs";
import { licences } from "./scripts/licences.mjs";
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

const EVERY_PAGE = fileURLToPath(new URL("tests/every-page.ts", import.meta.url));

/** The build that is compared with the sketch shows the ways to the pages of later issues too. */
const everyPage = {
  name: "every-page",
  enforce: "pre",
  resolveId: (path) => (path === "./logic/available" ? EVERY_PAGE : null),
};

export default defineConfig(({ mode }) => ({
  plugins: [breakpoints, licences, svelte({ compilerOptions: { runes: true } }), ...(mode === "sketch" ? [everyPage] : [])],
  build: {
    outDir: mode === "sketch" ? "dist-sketch" : "dist",
    target: ["chrome120", "firefox121", "safari17.4"],
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    reportCompressedSize: false,
  },
  test: { include: ["tests/unit/**/*.test.ts"] },
}));
