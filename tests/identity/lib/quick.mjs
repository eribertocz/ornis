// Many persons without a browser, for the load and the cuts of question 10: a login code opens the
// session, and the module receives its tokens as from a browser. Each person is a source of its own.

import assert from "node:assert/strict";
import { secret } from "./evidence.mjs";
import { parameters, pkce, redeem, useCode } from "./signin.mjs";

let sources = 0;

/** A loopback address that no other person of this run has. */
export function newSource() {
  sources += 1;
  return `127.${1 + Math.floor(sources / 62500)}.${Math.floor(sources / 250) % 250}.${1 + (sources % 250)}`;
}

/** Open a session of the person `id` with a login code; the cookies of it. */
export async function openSession(installation, id) {
  const from = newSource();
  const answer = await useCode(installation.provider, await installation.loginCode(id), { from });
  assert.equal(answer.status, 200);
  const cookie = answer.headers["set-cookie"].map((line) => line.split(";")[0]).join("; ");
  cookie.split("; ").forEach((entry) => secret(entry.slice(entry.indexOf("=") + 1)));
  return { id, from, cookie };
}

/** The tokens that `client` receives for an open session. */
export async function quickTokens(installation, session, client) {
  const { provider } = installation;
  const proof = pkce();
  const answer = await provider.call("GET", `/authorize?${new URLSearchParams(parameters(client, proof))}`, { from: session.from, headers: { cookie: session.cookie } });
  const back = new URL(answer.headers.location, provider.origin);
  assert.equal(back.origin, client.origin, `${answer.status} ${back.pathname}`);
  const tokens = await redeem(provider, client, secret(back.searchParams.get("code")), proof.verifier);
  assert.equal(tokens.status, 200);
  return tokens.body;
}

/** Whether a session of `openSession` is still open. */
export async function isOpen(provider, session) {
  return (await provider.call("GET", "/api/users/me", { from: session.from, headers: { cookie: session.cookie } })).status === 200;
}

/** Do `work` for each of `items`, `width` at a time; the results in their order. */
export async function inParallel(items, width, work) {
  const results = [];
  let next = 0;
  const worker = async () => {
    while (next < items.length) {
      const index = next;
      next += 1;
      results[index] = await work(items[index], index);
    }
  };
  await Promise.all(Array.from({ length: width }, worker));
  return results;
}
