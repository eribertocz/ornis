// What the job requires of the names, of the firewall and of a start that did not become ready.

import assert from "node:assert/strict";
import { test } from "node:test";
import { expectedRules, rulesProblem } from "../lib/firewall.mjs";
import { onlyAddressProblem, otherAdapterProblem } from "../lib/names.mjs";
import { notStartedProblem } from "../lib/results.mjs";
import { heldBeforeProblem, portTakenProblem, startTextsProblems } from "../lib/starts.mjs";

const HOST = "ornis-ci.local";
const ADDRESS = "192.168.1.20";

test("net_2_1 a name gives the address of start and no other", () => {
  assert.deepEqual(onlyAddressProblem("query", HOST, [ADDRESS], ADDRESS), []);
  for (const addresses of [[], ["172.20.0.1"], ["172.20.0.1", ADDRESS]]) {
    assert.equal(onlyAddressProblem("query", HOST, addresses, ADDRESS).length, 1);
  }
});

test("net_2_1 a name on another adapter is silent or gives the address of start", () => {
  assert.deepEqual(otherAdapterProblem("172.20.0.1", HOST, [], ADDRESS), []);
  assert.deepEqual(otherAdapterProblem("172.20.0.1", HOST, [ADDRESS], ADDRESS), []);
  assert.equal(otherAdapterProblem("172.20.0.1", HOST, ["172.20.0.1", ADDRESS], ADDRESS).length, 1);
});

test("prt_2_10 the firewall has the three rules, in any order, and nothing else", () => {
  const expected = expectedRules("pocket-id", "C:\\data\\pocket-id.exe", "C:\\test\\ornis-practical-test.exe");
  assert.deepEqual(rulesProblem([...expected].reverse(), expected), []);
  assert.deepEqual(rulesProblem([], []), []);
  assert.equal(rulesProblem(expected.slice(1), expected).length, 1);
  assert.equal(rulesProblem([{ ...expected[0], profile: "Any" }, ...expected.slice(1)], expected).length, 1);
  assert.equal(rulesProblem([expected[1]], []).length, 1);
});

test("prt_3_1 only a candidate with no program for the platform may leave the names unchecked", () => {
  const lines = ["Getting the provider rauthy 0.38.4.", "rauthy publishes no program for this system.", "The step failed."];
  assert.deepEqual(notStartedProblem(undefined, { lines, code: 1 }), []);
  assert.equal(notStartedProblem({ url: "u" }, { lines, code: 1 }).length, 1);
  assert.equal(notStartedProblem(undefined, { lines: ["Getting the provider."], code: 1 }).length, 1);
  assert.equal(notStartedProblem(undefined, { lines: [], code: undefined }).length, 1);
});

test("prt_2_11 a start that finds a port in use says so alone, exits 1 and leaves nothing", () => {
  const line = "Port 443 of this computer is in use. If a test was left running, run ornis-practical-test stop; otherwise close the program that uses it. Then start again.";
  assert.deepEqual(portTakenProblem({ status: 1, stdout: `${line}\r\n` }, 443, false), []);
  assert.equal(portTakenProblem({ status: 0, stdout: `${line}\n` }, 443, false).length, 1);
  assert.equal(portTakenProblem({ status: 1, stdout: `${line}\nGetting the provider.\n` }, 443, false).length, 1);
  assert.equal(portTakenProblem({ status: 1, stdout: `${line}\n` }, 443, true).length, 1);
});

test("prt_2_11 a port that the runner holds is said to be so, with its holder", () => {
  const problem = heldBeforeProblem(443, new Error("listen EADDRINUSE"), "sockets of 80, 443 and 8443:\nLISTEN other");
  assert.match(problem, /^port 443 was in use before the test started .*EADDRINUSE/);
  assert.match(problem, /LISTEN other$/);
});

test("prt_2_12 and prt_3_3 a start prints a new link, and the notice only when the network is not private", async () => {
  const notice = "The network of this computer is not private, so no other device reaches this test. Mark it as private in the network settings of Windows.";
  const started = (link, ...after) => ({ link, lines: ["Ready. On each device.", ...after] });
  assert.deepEqual(await startTextsProblems(started("a", notice), { notice: true }, 0), []);
  assert.deepEqual(await startTextsProblems(started("b"), { notice: false, before: "a" }, 0), []);
  assert.equal((await startTextsProblems(started("a"), { notice: true }, 0)).length, 1);
  assert.equal((await startTextsProblems(started("b", notice), { notice: false, before: "a" }, 0)).length, 1);
  assert.equal((await startTextsProblems(started("a"), { notice: false, before: "a" }, 0)).length, 1);
  assert.equal((await startTextsProblems(started(undefined), { notice: false }, 0)).length, 1);
});
