// How a test states what it saw without showing a secret (ENG-1.15): every secret, token, code and
// one-time link is kept here when it is made, and no line or error leaves a test with one inside.

import assert from "node:assert/strict";
import { test } from "node:test";

const kept = new Set();

/** Keep `value` as a secret and give it back. */
export function secret(value) {
  if (typeof value === "string" && value.length >= 6) {
    kept.add(value);
    // The signature and the claims of a token are secrets on their own.
    if (value.split(".").length === 3) {
      value.split(".").slice(1).forEach((part) => part.length >= 6 && kept.add(part));
    }
  }
  return value;
}

/** Whether `text` has any secret that was kept. */
export function holdsSecret(text) {
  return [...kept].some((value) => text.includes(value));
}

/** `text` with every kept secret, and every one-time code of an address, hidden. */
export function hide(text) {
  let hidden = String(text);
  for (const value of kept) {
    hidden = hidden.split(value).join("(hidden)");
  }
  return hidden.replace(/\/lc\/(?!\(hidden\))[^/?#\s"]+/g, "/lc/(hidden)").replace(/([?&](?:code|token|state|interaction)=)[^&#\s"]+/g, "$1(hidden)");
}

/** A test that passes `say` to `body` to state what was seen; errors leave it with the secrets hidden. */
export function prove(name, options, body) {
  test(name, options, async (context) => {
    const say = (line) => {
      assert.ok(!holdsSecret(line), "a line of evidence holds a secret");
      context.diagnostic(line);
    };
    try {
      await body(say, context);
    } catch (thrown) {
      const error = new Error(hide(thrown?.message ?? thrown));
      error.stack = hide(thrown?.stack ?? "");
      throw error;
    }
  });
}

/** Wait `milliseconds`. */
export function pause(milliseconds) {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

/**
 * Ask `question` every `every` milliseconds until its answer is true; the seconds since `begun`, or
 * `undefined` after `seconds`.
 */
export async function secondsUntil(question, { begun = Date.now(), seconds = 30, every = 100 } = {}) {
  while (Date.now() - begun < seconds * 1000) {
    if (await question()) {
      return Number(((Date.now() - begun) / 1000).toFixed(1));
    }
    await pause(every);
  }
  return undefined;
}
