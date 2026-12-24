// Each check with an example that fails and one that passes (ENG-2.1).
import assert from "node:assert/strict";
import { test } from "node:test";
import { catalogProblems, sharedProblems, unusedKeys } from "./catalogs.mjs";
import { codeProblems } from "./code.mjs";
import { interfaceProblems } from "./interface.mjs";
import { literalProblems } from "./literals.mjs";
import { packageProblems, parseApproved } from "./packages.mjs";
import { sentenceProblems } from "./sentences.mjs";
import { ignoredFolders, treeProblems } from "./tree.mjs";
import { noticeOf, packageOf } from "../licences.mjs";
import { verify } from "../generate/tokens.mjs";
import { readFromRepository } from "../files.mjs";

const TOKENS = "--space-8: 8px;\n--color-text: #000000;\n--color-chart-1: #000000;";
const css = (body) => literalProblems("a.css", `.a { ${body} }`, TOKENS);

test("eng_1_12 a literal color, size, typeface or duration fails, and a token passes", () => {
  const literals = ["color: #0e1116", "color: rgb(1 2 3)", "color: white", "margin: 8px", "padding: 0.5rem", "transition: all 200ms", "transition: all .2s", "font-family: Arial", "font-weight: 600", "z-index: 3"];
  for (const literal of literals) assert.notDeepEqual(css(literal), [], literal);
  assert.deepEqual(css("color: var(--color-text); margin: calc(2 * var(--space-8)) 0; inline-size: 100%; block-size: 100dvh"), []);
  assert.deepEqual(literalProblems("a.css", "/* 8px of #fff */", TOKENS), []);
});

test("exp_7_1 a token that Ceyx does not publish, and one of the chart palette, fail", () => {
  assert.equal(css("color: var(--color-invented)").length, 1);
  assert.equal(css("color: var(--color-chart-1)").length, 1);
});

test("eng_1_12 a literal in a component fails", () => {
  assert.equal(literalProblems("a.svelte", '<p style="color: red">1</p>', TOKENS).length, 1);
  assert.equal(literalProblems("a.ts", 'const color = "#1463c9";', TOKENS).length, 1);
});

test("exp_7_2 a copy of the tokens that is not that of Ceyx is refused", () => {
  assert.throws(() => verify("{}", { document: "a.json", version: "0.3.0", sha256: "0".repeat(64) }), /is not that of Ceyx 0\.3\.0/);
});

test("eng_1_9 a sentence outside the catalog fails, in the markup, in an attribute and in the code", () => {
  const failing = ["<p>Back up now</p>", '<button aria-label="Close">1</button>', '<script lang="ts">const text = "Back up now";</script>', "<p>{`Back up ${1}`}</p>"];
  for (const source of failing) assert.equal(sentenceProblems("a.svelte", source).length, 1, source);
  assert.equal(sentenceProblems("a.ts", 'export const text = "Nothing changed.";').length, 1);
  const passing = '<script lang="ts">const key = "backups.now";</script><p class="stack small" translate="no">Ornis</p><p>{key}: · 1</p>';
  assert.deepEqual(sentenceProblems("a.svelte", passing), []);
});

test("eng_1_9 a key missing in a language, another placeholder, and a familiar address fail", () => {
  assert.equal(catalogProblems({ en: { a: "One", b: "Two" }, es: { a: "Uno" } }).length, 1);
  assert.equal(catalogProblems({ en: { a: "{name} left" }, es: { a: "{person} sale" } }).length, 1);
  assert.equal(catalogProblems({ en: { a: "Your account" }, es: { a: "Tu cuenta" } }).length, 1);
  assert.equal(catalogProblems({ en: { a: "One <i>" }, es: { a: "Uno" } }).length, 1);
  assert.equal(catalogProblems({ en: { a: "One {" }, es: { a: "Uno" } }).length, 1);
  const good = { en: { a: "{count, plural, one {# day} other {# days}}" }, es: { a: "{count, plural, one {# día} other {# días}}" } };
  assert.deepEqual(catalogProblems(good), []);
});

test("eng_1_9 a text that a program also says is the same, and nobody keeps a key that is not said", () => {
  assert.equal(sharedProblems("en", { a: "One" }, { a: "Two" }).length, 1);
  assert.deepEqual(sharedProblems("en", { a: "One", b: "Two" }, { a: "One" }), []);
  assert.deepEqual(unusedKeys(["a.one", "b.two", "c.three"], 'say("a.one"); say(`b.${state}`)'), ["c.three"]);
});

test("eng_1_11 any, a non-null assertion, a silenced check, and a door to the browser fail", () => {
  const failing = ["let a: any;", "const a = b!;", "// @ts-ignore\nconst a = 1;", "a.innerHTML = b;", "localStorage.getItem(a);", "window.sessionStorage.clear();", "document.cookie = a;", "eval(a);", "void fetch(a);", "new EventSource(a);", "const a = Math.random();", "const a = Date.now();", "const a = new Date();"];
  for (const source of failing) assert.equal(codeProblems("src/a.ts", source).length, 1, source);
  assert.equal(codeProblems("src/a.svelte", "<p>{@html a}</p>").length, 1);
  assert.deepEqual(codeProblems("src/client/browser.ts", "void fetch(a); const now = performance.now();"), []);
  assert.deepEqual(codeProblems("src/a.ts", "const a = new Date(b); const c: unknown = a?.d ?? 1;"), []);
});

test("eng_1_3 a function of 51 lines and a file of 401 fail", () => {
  const body = (lines) => `function a() {\n${"b();\n".repeat(lines - 2)}}`;
  assert.equal(codeProblems("src/a.ts", body(51)).length, 1);
  assert.deepEqual(codeProblems("src/a.ts", body(50)), []);
  assert.equal(codeProblems("src/a.ts", "b();\n".repeat(400)).length, 1);
});

test("eng_1_11 a package outside the list, another version or licence, or one that TEC-1 does not name fails", () => {
  const entry = { version: "1.0.0", license: "MIT", integrity: "sha512-a", resolved: "https://registry.npmjs.org/a" };
  const lock = (name, over = {}) => ({ packages: { "": { devDependencies: { [name]: "1.0.0" } }, [`node_modules/${name}`]: { ...entry, ...over } } });
  const approved = { svelte: { version: "1.0.0", licence: "MIT" } };
  assert.deepEqual(packageProblems(lock("svelte"), approved), []);
  assert.equal(packageProblems(lock("svelte", { version: "1.0.1" }), approved).length, 1);
  assert.equal(packageProblems(lock("svelte", { resolved: "https://example.com/a" }), approved).length, 1);
  assert.equal(packageProblems(lock("svelte", { license: "MPL-2.0" }), { svelte: { version: "1.0.0", licence: "MPL-2.0" } }).length, 1);
  assert.equal(packageProblems(lock("left"), { left: approved.svelte }).length, 1);
  assert.equal(packageProblems(lock("svelte"), {}).length, 1);
  assert.equal(packageProblems(lock("svelte"), { ...approved, old: approved.svelte }).length, 1);
  assert.deepEqual(parseApproved('# a\n[console."@a/b"]\nversion = "1"\n').console, { "@a/b": { version: "1" } });
});

test("eng_1_5 a package that reaches the browser without the text of its licence fails", () => {
  assert.match(noticeOf("svelte"), /^svelte \d+\.\d+\.\d+ \(MIT\)\n\n[^]*Permission is hereby granted/);
  assert.throws(() => noticeOf("nobody"), /has no text of its licence/);
  assert.equal(packageOf("/a/node_modules/@b/c/d.js"), "@b/c");
  assert.equal(packageOf("/a/src/d.js"), null);
});

test("eng_1 a file that a program made, or in a folder that nobody named, fails", () => {
  assert.deepEqual(treeProblems(["src/a.ts", ".gitignore", "tests/browser/references/chromium/a-light-phone.png"]), []);
  assert.deepEqual(treeProblems(["pr/re2/a.png", "pr/re2/b.png"]), ["pr has no place in console/"]);
  assert.equal(treeProblems(["src/a.webp", "tests/browser/a.png", "tests/browser/references/a.zip"]).length, 3);
  assert.deepEqual(ignoredFolders("dist/\ntypes/\n"), ["dist", "types"]);
});

const DOCUMENT = JSON.parse(readFromRepository("crates/ornis-console/openapi.json"));
const TEXTS = new Set(["error.busy.happened"]);
const CODES = (JSON.stringify(DOCUMENT).match(/ORN_[A-Z]+_[A-Z_]+/g) ?? []).map((code) => `\`${code}\``).join();
const changed = (change) => {
  const document = structuredClone(DOCUMENT);
  change(document.paths["/api/1/backups"], document);
  return interfaceProblems(document, CODES, TEXTS).length;
};

test("arc_3_2 an operation without a permission, an example of another form and an unknown code fail", () => {
  assert.equal(changed(() => undefined), 0);
  assert.equal(changed(({ post }) => delete post["x-permission"]), 1);
  assert.equal(changed(({ post }) => (post["x-permission"].roles = ["owner"])), 1);
  assert.equal(changed(({ post }) => (post["x-permission"].roles = ["anyone"])), 1);
  assert.equal(changed(({ post }) => (post.parameters = [])), 1);
  assert.equal(changed(({ post }) => (post["x-permission"].confirmation = true)), 1);
  assert.equal(changed(({ get }) => delete get.responses[401]), 1);
  assert.equal(changed(({ get }) => (get.responses[200].content["application/json"].example.kept = 1)), 1);
  assert.equal(interfaceProblems(DOCUMENT, "", TEXTS).length > 0, true);
});
