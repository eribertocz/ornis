// The shape of the results file (PRT-5.1).

import assert from "node:assert/strict";
import { test } from "node:test";
import { ITEMS, notTried, resultsText, row, sorted } from "../lib/results.mjs";

test("prt_5_1 the rows are sorted by candidate, platform and item", () => {
  const rows = [
    row("rauthy", "linux-x86-64", "M1", "yellow", "It could not be tried"),
    row("pocket-id", "windows-x86-64", "M2", "green"),
    row("pocket-id", "linux-x86-64", "M2", "green"),
    row("pocket-id", "linux-x86-64", "M10", "green"),
  ];
  assert.deepEqual(
    sorted(rows).map((entry) => `${entry.candidate} ${entry.platform} ${entry.item}`),
    ["pocket-id linux-x86-64 M10", "pocket-id linux-x86-64 M2", "pocket-id windows-x86-64 M2", "rauthy linux-x86-64 M1"]
  );
});

test("prt_5_1 a row has the five fields, its note empty when green and one sentence otherwise", () => {
  assert.deepEqual(row("pocket-id", "linux-x86-64", "M9", "green", "ignored"), {
    candidate: "pocket-id",
    platform: "linux-x86-64",
    item: "M9",
    result: "green",
    note: "",
  });
  assert.equal(row("pocket-id", "linux-x86-64", "M13", "yellow", "No introspection\nanswered").note, "No introspection answered.");
  assert.throws(() => row("pocket-id", "linux-x86-64", "M6", "green"));
  assert.throws(() => row("pocket-id", "freebsd", "M1", "green"));
  assert.throws(() => row("pocket-id", "linux-x86-64", "M1", "blue"));
});

test("prt_5_1 a candidate with no program is red for M7 and yellow for every other item", () => {
  const rows = notTried("rauthy", "windows-x86-64", "Rauthy publishes no program for this system");
  assert.equal(rows.length, ITEMS.length);
  for (const entry of rows) {
    assert.equal(entry.result, entry.item === "M7" ? "red" : "yellow");
  }
  assert.ok(resultsText(rows).endsWith("]\n"));
});

test("eng_1_5 every package of the lock file is approved in browser-dependencies.toml", async () => {
  const { readFileSync } = await import("node:fs");
  const lock = JSON.parse(readFileSync(new URL("../package-lock.json", import.meta.url), "utf8"));
  const approved = readFileSync(new URL("../../../browser-dependencies.toml", import.meta.url), "utf8");
  for (const [path, entry] of Object.entries(lock.packages)) {
    if (!path) {
      continue;
    }
    const name = path.replace(/^.*node_modules\//, "");
    const block = approved.split(`[packages.${name}]`)[1]?.split("[packages.")[0] || "";
    assert.match(block, new RegExp(`version = "${entry.version.replace(/\./g, "\\.")}"`), name);
    assert.match(block, new RegExp(`licence = "${entry.license}"`), name);
  }
});
