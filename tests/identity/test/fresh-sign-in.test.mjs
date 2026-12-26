// Question 5: a fresh sign-in (ACS-3.5), and what a session that is already open is worth.

import assert from "node:assert/strict";
import { pause, prove } from "../lib/evidence.mjs";
import { authorize, enroll, parameters, pkce, signIn, signOut } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage();
const ornis = () => scene.installation.clients["ornis-console"];
const plain = { scope: "openid", resource: undefined };

/** Sign in on the console with `changes`; the claims of the ID token, the passkeys asked and the instant. */
async function confirm(device, changes) {
  const asked = device.authenticator.assertions;
  const begun = Date.now() / 1000;
  const tokens = await signIn(device, ornis(), { ...plain, ...changes });
  const token = claims(tokens.id_token);
  return { token, asked: device.authenticator.assertions - asked, fresh: token.auth_time >= Math.floor(begun) - 1 };
}

const shown = (seen) => `passkey asked ${seen.asked} times; auth_time ${seen.fresh ? "of now" : "of before"}; amr ${JSON.stringify(seen.token.amr)}`;

prove("acs_3_5_max_age_zero_within_a_minute_of_a_passkey_sign_in", { timeout: 300000 }, async (say) => {
  const { device } = await scene.person("ornis-administrator");
  await signOut(device);
  const first = await confirm(device, {});
  assert.equal(first.asked, 1);
  await pause(2500);
  for (const [name, changes] of Object.entries({ "max_age=0": { max_age: "0" }, "prompt=login": { prompt: "login" }, "both": { max_age: "0", prompt: "login" } })) {
    const soon = await confirm(device, changes);
    say(`${name}, seconds after a sign-in with the passkey: ${shown(soon)}`);
    assert.equal(soon.asked, 0);
    assert.equal(soon.fresh, true);
  }
  await pause(61000);
  // Each confirmation takes two of the five that a source has, which come back one every ten seconds.
  for (const [name, changes] of Object.entries({ "max_age=0": { max_age: "0" }, "max_age=0 again": { max_age: "0" }, "prompt=login": { prompt: "login" } })) {
    const later = await confirm(device, changes);
    say(`${name}, more than a minute after that sign-in: ${shown(later)}`);
    assert.equal(later.asked, 1);
    assert.equal(later.fresh, true);
    assert.deepEqual(later.token.amr, ["phr"]);
    await pause(20000);
  }
  const silent = await confirm(device, {});
  say(`nothing special: ${shown(silent)}`);
  assert.equal(silent.asked, 0);
  assert.equal(silent.fresh, false);
  const none = await authorize(device, ornis(), parameters(ornis(), pkce(), { ...plain, prompt: "none", max_age: "0" }));
  assert.equal(none.get("error"), "login_required");
});

prove("acs_3_5_a_session_opened_with_a_login_code_has_no_passkey_and_enters_the_modules", {}, async (say) => {
  const { installation } = scene;
  const id = await installation.createPerson("code-only", "ornis-administrator");
  const device = await scene.device();
  assert.equal((await device.call("POST", "/api/one-time-access-token", { token: await installation.loginCode(id) })).status, 200);
  const tokens = await signIn(device, installation.clients.ceyx);
  const token = claims(tokens.id_token);
  assert.equal(device.authenticator.assertions + device.authenticator.passkeys, 0);
  assert.deepEqual(token.amr, ["otp"]);
  assert.ok(claims(tokens.access_token).ornis_scopes.includes("accipiter:admin"));
  assert.ok(tokens.refresh_token);
  say(`a login code alone, no passkey made: the module gives tokens with every scope of an administrator, amr ${JSON.stringify(token.amr)}, and a refresh token`);
  const fresh = await authorize(device, ornis(), parameters(ornis(), pkce(), { ...plain, max_age: "0" }), { seconds: 6 });
  assert.equal(fresh, undefined);
  say("max_age=0 in that session: no code comes back, there is no passkey to use");
  await enrollFromSession(device);
  await signIn(device, ornis(), { ...plain, max_age: "0" });
  say("it makes a passkey from that session, and max_age=0 passes with it");
});

/** Make a passkey from the open session of `device`, as the button of the account does. */
async function enrollFromSession(device) {
  const before = device.authenticator.passkeys;
  await device.open("/signup/add-passkey");
  assert.ok(await device.advance(["Add passkey"], async () => device.authenticator.passkeys > before), await device.explained());
  await pause(1500);
}

prove("acs_3_5_whoever_has_an_open_session_adds_a_passkey_and_confirms_with_it", { timeout: 300000 }, async (say) => {
  const victim = await scene.person("ornis-administrator");
  const thief = await scene.device();
  await thief.context.addCookies(await victim.device.context.cookies());
  await pause(61000);
  assert.equal(thief.authenticator.passkeys, 0);
  await enrollFromSession(thief);
  const seen = await confirm(thief, { max_age: "0" });
  assert.equal(seen.token.sub, victim.id);
  assert.equal(seen.asked, 1);
  assert.equal(seen.fresh, true);
  say(`another browser with the open session of an administrator of Ornis, without its passkey: it adds one of its own, and max_age=0 gives ${shown(seen)}`);
  const passkeys = (await scene.installation.ornis("GET", `/api/admin/users/${victim.id}/webauthn-credentials`)).body.length;
  assert.equal(passkeys, 2);
});

prove("acs_3_5_amr_does_not_change_when_a_code_session_confirms_with_a_passkey", { timeout: 300000 }, async (say) => {
  const { installation } = scene;
  const id = await installation.createPerson("code-then-passkey", "ornis-reader");
  const device = await scene.device();
  await enroll(device, await installation.loginCode(id));
  const seen = await confirm(device, { max_age: "0" });
  assert.equal(seen.asked, 1);
  say(`the session of an invitation, once its passkey exists, with max_age=0: ${shown(seen)}`);
  assert.deepEqual(seen.token.amr, ["otp"]);
});

prove("acs_3_5_many_confirmations_in_a_row_are_limited", {}, async (say) => {
  const { device } = await scene.person("ornis-administrator");
  const statuses = [];
  for (let number = 0; number < 7; number += 1) {
    statuses.push((await device.call("POST", "/api/webauthn/reauthenticate")).status);
  }
  say(`seven calls in a row of POST /api/webauthn/reauthenticate, of which a page makes two for each confirmation: ${statuses.join(", ")}`);
  assert.ok(statuses.includes(429));
});
