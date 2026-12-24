// What `ornis` can do, with the permissions of IDP-4.8, about what questions 1, 4, 5 and 9 found.

import assert from "node:assert/strict";
import { prove, secondsUntil, secret } from "../lib/evidence.mjs";
import { isOpen, openSession } from "../lib/quick.mjs";
import { LEAVE, authorize, enroll, parameters, pkce, renew, signIn, signOut, useCode } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage();
const ornis = (...words) => scene.installation.ornis(...words).then((answer) => answer.status);
const noticeAfter = (id, begun) => secondsUntil(async () => scene.installation.receiver.about(id, begun).length > 0, { begun, seconds: 6 });

/** A person whose module would receive no notice when its sessions end: its grant has no session. */
async function withoutSession() {
  const { ceyx } = scene.installation.clients;
  const { id, device } = await scene.person("ornis-administrator");
  await signOut(device);
  await device.page.evaluate(() => localStorage.clear());
  return { id, tokens: await signIn(device, ceyx, {}, { stay: LEAVE }) };
}

prove("idp_7_8_lowered_by_way_of_no_group_the_module_always_receives_the_notice", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, tokens } = await withoutSession();
  const begun = Date.now();
  await installation.move(id, undefined);
  assert.equal(await ornis("DELETE", `/api/admin/users/${id}/sessions`), 204);
  await installation.move(id, "ornis-reader");
  const notice = await noticeAfter(id, begun);
  assert.notEqual(notice, undefined);
  assert.equal(installation.receiver.about(id, begun)[0].claims.sid, undefined);
  assert.equal((await renew(provider, ceyx, tokens.refresh_token)).body.error, "invalid_grant");
  say(`no group, end of the sessions, then the new group: notice after ${notice} s, without sid, and the refresh token is revoked`);
});

prove("idp_7_8_deactivated_and_activated_the_module_always_receives_the_notice", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, tokens } = await withoutSession();
  const begun = Date.now();
  assert.equal(await ornis("PATCH", `/api/admin/users/${id}`, { disabled: true }), 200);
  assert.equal(await ornis("PATCH", `/api/admin/users/${id}`, { disabled: false }), 200);
  assert.notEqual(await noticeAfter(id, begun), undefined);
  assert.equal((await renew(provider, ceyx, tokens.refresh_token)).body.error, "invalid_grant");
  say("deactivated and activated again: a notice, and the refresh token stays revoked. It serves a lost device too");
});

prove("idp_8_5_ornis_voids_a_code_by_using_it_itself", {}, async (say) => {
  const { installation, provider } = scene;
  const id = await installation.createPerson("voided", "ornis-reader");
  const code = await installation.loginCode(id);
  const session = await openSession(installation, id);
  assert.equal((await useCode(provider, code, { from: "127.9.9.9" })).status, 200);
  assert.equal(await ornis("DELETE", `/api/admin/users/${id}/sessions`), 204);
  assert.equal(await isOpen(provider, session), false);
  assert.equal((await useCode(provider, code, { from: "127.9.9.8" })).status, 401);
  say("ornis keeps the code in memory, uses it and ends the sessions that it opened: nobody can use it after");
});

prove("acs_3_5_the_session_ended_first_a_confirmation_is_a_new_sign_in", {}, async (say) => {
  const { installation } = scene;
  const console = installation.clients["ornis-console"];
  const plain = { scope: "openid", resource: undefined };
  const id = await installation.createPerson("confirms", "ornis-administrator");
  const device = await scene.device();
  await enroll(device, await installation.loginCode(id));
  const first = claims((await signIn(device, console, plain)).id_token);
  assert.deepEqual(first.amr, ["otp"]);
  const sessions = (await installation.ornis("GET", `/api/admin/users/${id}/sessions`)).body;
  assert.ok(sessions.some((session) => session.id === first.sid));
  assert.equal(await ornis("DELETE", `/api/admin/users/${id}/sessions/${first.sid}`), 204);
  const asked = device.authenticator.assertions;
  const second = claims((await signIn(device, console, { ...plain, max_age: "0" })).id_token);
  say(`the session named by sid ended by ornis, then max_age=0: passkey asked ${device.authenticator.assertions - asked} times, amr ${JSON.stringify(second.amr)}`);
  assert.equal(device.authenticator.assertions - asked, 1);
  assert.deepEqual(second.amr, ["phr"]);
});

prove("acs_3_5_ornis_sees_a_passkey_that_a_session_added", {}, async (say) => {
  const { installation } = scene;
  const { id } = await scene.person("ornis-administrator");
  const log = (await installation.ornis("GET", "/api/admin/audit-logs?pagination[limit]=100")).body.data;
  const event = log.find((entry) => entry.userID === id && /PASSKEY/i.test(entry.event));
  assert.ok(event);
  const [passkey] = (await installation.ornis("GET", `/api/admin/users/${id}/webauthn-credentials`)).body;
  assert.ok(passkey.id && passkey.createdAt);
  say(`the log of the provider has ${event.event} with ${Object.keys(event.data).join(" and ")}, and the list of passkeys the id and the instant of each: ornis can compare them with those made through its links`);
});

prove("idp_4_5_an_invited_person_without_a_group_until_its_passkey_exists", {}, async (say) => {
  const { installation } = scene;
  const { ceyx } = installation.clients;
  const id = await installation.createPerson("waits", undefined);
  const device = await scene.device();
  assert.equal((await device.call("POST", "/api/one-time-access-token", { token: await installation.loginCode(id) })).status, 200);
  assert.equal(await authorize(device, ceyx, parameters(ceyx, pkce()), { seconds: 4 }), undefined);
  await enroll(device, await installation.loginCode(id));
  await installation.move(id, "ornis-reader");
  assert.ok((await signIn(device, ceyx)).access_token);
  say("in no group: its code opens a session that no client accepts, and it makes its passkey; put in its group after, it signs in");
});

prove("idp_4_8_without_groups_write_a_person_is_still_moved", {}, async (say) => {
  const { installation, provider } = scene;
  const { groups } = installation;
  const id = await installation.createPerson("narrow", "ornis-reader");
  const token = secret((await installation.askToken("users:read users:write groups:read")).body.access_token);
  const narrow = (method, path, body) => provider.call(method, path, { body, headers: { authorization: `Bearer ${token}` } });
  assert.equal((await narrow("PUT", `/api/admin/users/${id}/user-groups`, { userGroupIds: [groups["ornis-author"]] })).status, 200);
  assert.equal((await narrow("PUT", `/api/admin/user-groups/${groups["ornis-author"]}/allowed-clients`, { clientIds: [] })).status, 403);
  const group = (await narrow("GET", `/api/admin/user-groups/${groups["ornis-author"]}`)).body;
  assert.ok(group.allowedClients.some((client) => client.id === "ceyx"));
  assert.ok(group.customClaims.some((claim) => claim.key === "ornis_scopes"));
  say("a token without groups:write moves a person to another group, reads the clients and the claims of a group, and is refused to change them");
});

prove("idp_4_11_a_passkey_added_by_another_browser_is_seen_and_taken_away_whole", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, device } = await scene.person("ornis-administrator");
  const list = `/api/admin/users/${id}/webauthn-credentials`;
  const known = (await installation.ornis("GET", list)).body.map((passkey) => passkey.id);
  const events = async () => (await installation.ornis("GET", "/api/admin/audit-logs?pagination[limit]=100")).body.data.filter((entry) => entry.userID === id && entry.event === "PASSKEY_ADDED").length;
  const before = await events();
  const thief = await scene.device();
  await thief.context.addCookies(await device.context.cookies());
  const tokens = await signIn(thief, ceyx);
  await thief.open("/signup/add-passkey");
  assert.ok(await thief.advance(["Add passkey"], async () => (await installation.ornis("GET", list)).body.length > known.length));
  const seen = await secondsUntil(async () => (await events()) > before, { seconds: 10 });
  assert.notEqual(seen, undefined);
  say(`GET /api/admin/audit-logs, with the permission of the client, has PASSKEY_ADDED ${seen} s after the list of passkeys has the new one`);

  const added = (await installation.ornis("GET", list)).body.filter((passkey) => !known.includes(passkey.id));
  assert.equal(added.length, 1);
  assert.equal(await ornis("DELETE", `${list}/${added[0].id}`), 204);
  assert.equal(await ornis("DELETE", `/api/admin/users/${id}/sessions`), 204);
  assert.equal(await thief.signedIn(), false);
  assert.equal((await renew(provider, ceyx, tokens.refresh_token)).body.error, "invalid_grant");
  assert.equal((await thief.call("GET", "/api/webauthn/register/start")).status, 401);
  assert.equal(await authorize(thief, ceyx, parameters(ceyx, pkce()), { seconds: 5 }), undefined);
  assert.deepEqual((await installation.ornis("GET", list)).body.map((passkey) => passkey.id), known);
  assert.ok((await signIn(device, ceyx)).access_token);
  say("the added passkey removed and then the sessions ended: the other browser has no session, no renewal, no second passkey and no sign-in; the person signs in with its own");
});
