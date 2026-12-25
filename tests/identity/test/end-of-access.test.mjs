// Question 4: how fast each thing ends when a person is deactivated, removed or moved
// (ACS-4.1, IDP-7.8), also when the module does not receive the notice.

import assert from "node:assert/strict";
import { pause, prove, secondsUntil } from "../lib/evidence.mjs";
import { LEAVE, authorize, parameters, pkce, renew, signIn, signOut } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage();

/** What the provider answers about an access token at the address of the person's claims. */
async function answersFor(token) {
  return (await scene.provider.call("GET", "/api/oidc/userinfo", { headers: { authorization: `Bearer ${token}` } })).status === 200;
}

/** Change a person that has everything open, and measure the end of each thing in seconds. */
async function measure(change) {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const person = await scene.person("ornis-administrator");
  const tokens = await signIn(person.device, ceyx);
  assert.ok(await answersFor(tokens.access_token));
  const begun = Date.now();
  const status = await change(person);
  const seconds = 5;
  const session = await secondsUntil(async () => !(await person.device.signedIn()), { begun, seconds });
  const accepted = !(await answersFor(tokens.access_token));
  const renewed = await renew(provider, ceyx, tokens.refresh_token);
  await secondsUntil(async () => installation.receiver.about(person.id, begun).length > 0, { begun, seconds });
  await pause(300);
  const notices = installation.receiver.about(person.id, begun);
  return {
    person,
    tokens,
    status,
    session,
    renewal: renewed.status === 200 ? "works" : renewed.body.error,
    renewed: renewed.body,
    userinfo: accepted ? "refused" : "answers",
    notice: notices.length ? Number(((notices[0].at - begun) / 1000).toFixed(1)) : undefined,
    notices,
  };
}

const shown = (seen) => `session ends: ${seen.session ?? "no"} s; renewal: ${seen.renewal}; the claims of the person with the live access token: ${seen.userinfo}; notice: ${seen.notice ?? "none in 5"} s (${seen.notices.length}, ${seen.notices.filter((notice) => notice.claims.sid).length} with sid)`;
const ornis = (...words) => scene.installation.ornis(...words).then((answer) => answer.status);

prove("acs_4_1_deactivated_everything_ends_at_once", {}, async (say) => {
  const seen = await measure(({ id }) => ornis("PATCH", `/api/admin/users/${id}`, { disabled: true }));
  say(`PATCH {"disabled":true} ${seen.status}: ${shown(seen)}`);
  assert.ok(seen.session < 5 && seen.notice < 5);
  assert.equal(seen.renewal, "invalid_grant");
  assert.equal(seen.userinfo, "refused");
  assert.deepEqual(seen.notices.map((notice) => Boolean(notice.claims.sid)).sort(), [false, true]);
  const token = claims(seen.tokens.access_token);
  say(`the access token given before keeps its signature and its end, ${token.exp - token.iat} s after it was given`);
  // The provider may take its two instants on both sides of a second: one less, and never one more.
  assert.ok([299, 300].includes(token.exp - token.iat), `it lasts ${token.exp - token.iat} s`);
});

prove("acs_4_1_removed_everything_ends_at_once", {}, async (say) => {
  const seen = await measure(({ id }) => ornis("DELETE", `/api/admin/users/${id}`));
  say(`DELETE of the person ${seen.status}: ${shown(seen)}`);
  assert.ok(seen.session < 5 && seen.notice < 5);
  assert.equal(seen.renewal, "invalid_grant");
});

prove("acs_4_1_moved_to_no_group_the_session_of_the_provider_stays", {}, async (say) => {
  const seen = await measure(({ id }) => ornis("PUT", `/api/admin/users/${id}/user-groups`, { userGroupIds: [] }));
  say(`PUT of no group ${seen.status}: ${shown(seen)}`);
  assert.equal(seen.session, undefined);
  assert.equal(seen.renewal, "access_denied");
  assert.equal(seen.userinfo, "refused");
  assert.ok(seen.notice < 5);
  const { ceyx } = scene.installation.clients;
  assert.equal(await authorize(seen.person.device, ceyx, parameters(ceyx, pkce()), { seconds: 5 }), undefined);
  say("a new sign-in on the module ends on a page of the provider and gives no code");
  await scene.installation.move(seen.person.id, "ornis-reader");
  assert.equal((await renew(scene.provider, ceyx, seen.tokens.refresh_token)).status, 200);
  say("put back in a group, the same refresh token works again: a change of group does not revoke it");
});

prove("acs_4_1_lowered_to_another_role_nothing_ends_by_itself", {}, async (say) => {
  const reader = scene.installation.groups["ornis-reader"];
  const seen = await measure(({ id }) => ornis("PUT", `/api/admin/users/${id}/user-groups`, { userGroupIds: [reader] }));
  say(`PUT of the group ornis-reader on an administrator ${seen.status}: ${shown(seen)}`);
  assert.equal(seen.session, undefined);
  assert.equal(seen.notice, undefined);
  assert.equal(seen.renewal, "works");
  assert.equal(seen.userinfo, "answers");
  assert.equal(claims(seen.tokens.access_token).ornis_scopes.includes("accipiter:admin"), true);
  assert.equal(claims(seen.renewed.access_token).ornis_scopes, "accipiter:discover accipiter:query accipiter:export");
  say("the first renewal has the scopes of a reader; the access token given before keeps those of an administrator until it ends");
});

prove("acs_4_1_lowered_and_its_sessions_ended_everything_ends_at_once", {}, async (say) => {
  const reader = scene.installation.groups["ornis-reader"];
  const seen = await measure(async ({ id }) => {
    await ornis("PUT", `/api/admin/users/${id}/user-groups`, { userGroupIds: [reader] });
    return ornis("DELETE", `/api/admin/users/${id}/sessions`);
  });
  say(`the same, then DELETE of the sessions ${seen.status}: ${shown(seen)}`);
  assert.ok(seen.session < 5 && seen.notice < 5);
  assert.equal(seen.renewal, "invalid_grant");
});

prove("idp_7_8_a_person_that_did_not_stay_signed_in_gives_no_notice_when_its_sessions_end", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, device } = await scene.person("ornis-administrator");
  await signOut(device);
  await device.page.evaluate(() => localStorage.clear());
  const tokens = await signIn(device, ceyx, {}, { stay: LEAVE });
  assert.equal(await device.signedIn(), false);
  assert.equal(claims(tokens.id_token).sid, undefined);
  say("signed in on the module with \"Don't stay signed in\": the session of the provider ends with the sign-in, and the ID token has no sid");
  const begun = Date.now();
  await installation.move(id, "ornis-reader");
  assert.equal(await ornis("DELETE", `/api/admin/users/${id}/sessions`), 204);
  const refused = await renew(provider, ceyx, tokens.refresh_token);
  assert.equal(refused.body.error, "invalid_grant");
  const notice = await secondsUntil(async () => installation.receiver.about(id, begun).length > 0, { begun, seconds: 6 });
  say(`lowered, and DELETE of its sessions: the renewal answers invalid_grant, and the module receives ${notice === undefined ? "no notice" : "a notice"}`);
  assert.equal(notice, undefined);
});

prove("idp_7_8_the_offline_grant_outlives_a_sign_out_and_then_ends_without_a_notice", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, device } = await scene.person("ornis-administrator");
  const tokens = await signIn(device, ceyx);
  let begun = Date.now();
  await signOut(device);
  const first = await secondsUntil(async () => installation.receiver.about(id, begun).length > 0, { begun, seconds: 5 });
  const renewed = await renew(provider, ceyx, tokens.refresh_token);
  assert.equal(renewed.status, 200);
  say(`the person signs out at the provider: notice after ${first} s, and the refresh token with offline_access still works`);
  begun = Date.now();
  assert.equal(await ornis("DELETE", `/api/admin/users/${id}/sessions`), 204);
  assert.equal((await renew(provider, ceyx, renewed.body.refresh_token)).body.error, "invalid_grant");
  const second = await secondsUntil(async () => installation.receiver.about(id, begun).length > 0, { begun, seconds: 6 });
  assert.equal(second, undefined);
  say("then DELETE of the sessions by ornis: the refresh token is revoked and no notice is sent");
});

prove("idp_7_8_a_module_that_is_stopped_receives_the_notice_only_within_its_tries", { timeout: 600000 }, async (say) => {
  const { installation, provider } = scene;
  const { receiver, clients } = installation;
  const { id, device } = await scene.person();
  const tokens = await signIn(device, clients.ceyx);
  await receiver.close();
  const begun = Date.now();
  const mark = provider.log.length;
  assert.equal(await ornis("PATCH", `/api/admin/users/${id}`, { disabled: true }), 200);
  assert.equal((await renew(provider, clients.ceyx, tokens.refresh_token)).body.error, "invalid_grant");
  await pause(1500);
  await receiver.open();
  const late = await secondsUntil(async () => receiver.about(id, begun).length > 0, { begun, seconds: 180 });
  const lines = provider.log.slice(mark).split("\n").filter((line) => /BackchannelLogout/.test(line)).length;
  say(`the module is stopped for the first 1.5 s: the renewal is refused at once, and the notice arrives after ${late ?? "more than 180"} s; ${lines} lines about it in the log`);
  assert.ok(late < 10, `the notice arrived after ${late} s`);

  const other = await scene.person();
  await signIn(other.device, clients.ceyx);
  receiver.answer = 503;
  const again = Date.now();
  await ornis("PATCH", `/api/admin/users/${other.id}`, { disabled: true });
  await secondsUntil(async () => receiver.about(other.id, again).length >= 8, { begun: again, seconds: 60, every: 500 });
  // Each wait was longer than the one before, from 2 to 5 seconds: a minute more has room for others.
  await pause(60000);
  receiver.answer = 200;
  const tries = receiver.about(other.id, again).map((notice) => ((notice.at - again) / 1000).toFixed(1));
  say(`a module that answers 503 receives the notices after ${tries.join(", ")} s and then no more in the next 60 s`);
  // Two notices, one with `sid` and one without, four times each.
  assert.equal(tries.length, 8);
});
