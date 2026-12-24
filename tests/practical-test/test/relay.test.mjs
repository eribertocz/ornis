// The way out of the network of its own in which the job runs the test on Linux.

import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createConnection, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { RELAYED, hostsFile, relay } from "../lib/relay.mjs";

test("prt_2_5 the way out leads to the hosts of the program and to no other", () => {
  const source = readFileSync(new URL("../../../crates/ornis-practical-test/src/download.rs", import.meta.url), "utf8");
  const [, list] = source.match(/ALLOWED_HOSTS: \[&str; \d+\] = \[([^\]]*)\]/);
  const allowed = [...list.matchAll(/"([^"]+)"/g)].map(([, host]) => host);
  assert.deepEqual(RELAYED.map(({ host }) => host), allowed);
  assert.equal(new Set(RELAYED.map(({ address }) => address)).size, allowed.length);
  assert.ok(hostsFile().startsWith("127.0.0.1 localhost\n10.98.0.11 github.com\n"));
});

const posix = { skip: process.platform === "win32" && "the job uses the relay on Linux only" };
test("prt_3_1 the relay carries both directions, and the end of each", posix, async () => {
  const folder = mkdtempSync(join(tmpdir(), "relay-"));
  const [far, near] = [join(folder, "far"), join(folder, "near")];
  // It answers only once the other side ended: the end of one direction leaves the other open.
  const server = createServer({ allowHalfOpen: true }, (socket) => {
    const chunks = [];
    socket.on("data", (chunk) => chunks.push(chunk));
    socket.on("end", () => socket.end(`heard ${Buffer.concat(chunks)}`));
  }).listen(far);
  const middle = createServer({ allowHalfOpen: true }, (from) => relay(from, createConnection({ path: far, allowHalfOpen: true }))).listen(near);
  await Promise.all([server, middle].map((each) => each.listening || once(each, "listening")));
  const client = createConnection({ path: near, allowHalfOpen: true });
  client.end("a question");
  let answer = "";
  for await (const chunk of client) {
    answer += chunk;
  }
  assert.equal(answer, "heard a question");
  server.close();
  const refused = createConnection({ path: near });
  refused.on("error", () => undefined);
  await once(refused, "close");
  middle.close();
  rmSync(folder, { recursive: true, force: true });
});
