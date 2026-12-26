// Question 7: the two clients that Nucifraga needs (IDP-7.4, IDP-7.5, ACS-1.8).

import assert from "node:assert/strict";
import { prove, secondsUntil } from "../lib/evidence.mjs";
import { done } from "../lib/preparation.mjs";
import { authorize, parameters, pkce, redeem, renew, signIn, signOut } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const READ = "accipiter:discover accipiter:query";
const scene = stage({
  prepare: async (installation) => {
    const { provider } = installation;
    // The second claim of the group of administrators, with the scopes to read (`acting-for-a-person.md`).
    const group = installation.groups["ornis-administrator"];
    const kept = done(await provider.prepare("GET", `/api/admin/user-groups/${group}`), "the group").customClaims.map(({ key, value }) => ({ key, value }));
    done(await provider.prepare("PUT", `/api/admin/custom-claims/user-group/${group}`, [...kept, { key: "ornis_scopes_read", value: READ }]), "its claims");
    const claimMappings = [{ claimName: "ornis_scopes", sourceType: "custom_claim", sourceValue: "ornis_scopes_read", scope: ["openid"], accessToken: true, idToken: false, userInfo: false }];
    const policy = done(await provider.prepare("POST", "/api/admin/claim-mapping-policies", { name: "ornis-read", claimMappings }), "the policy to read").id;
    const nucifraga = { host: "nucifraga.ornis.localhost", groups: ["ornis-administrator"], backchannelLogoutURL: installation.receiver.address };
    await installation.addClient("nucifraga-read", { ...nucifraga, claimMappingPolicyId: policy, skipConsent: false, refreshTokenDurationMinutes: 43200 });
    await installation.addClient("nucifraga-change", { ...nucifraga, requiresReauthentication: true, accessTokenDurationMinutes: 1, refreshTokenDurationMinutes: 1 });
  },
});

const ALLOW = { buttons: ["Continue to nucifraga-read"] };

prove("idp_7_4_a_client_of_one_group_with_offline_access_when_the_person_leaves_it", {}, async (say) => {
  const { installation, provider } = scene;
  const read = installation.clients["nucifraga-read"];
  const { id, device } = await scene.person("ornis-administrator");
  const tokens = await signIn(device, read, {}, ALLOW);
  let last = await renew(provider, read, tokens.refresh_token);
  assert.equal(last.status, 200);
  await signOut(device);
  last = await renew(provider, read, last.body.refresh_token);
  assert.equal(last.status, 200);
  const begun = Date.now();
  await installation.move(id, "ornis-reader");
  const refused = await renew(provider, read, last.body.refresh_token);
  const seconds = ((Date.now() - begun) / 1000).toFixed(1);
  assert.equal(refused.body.error, "access_denied");
  const notice = await secondsUntil(async () => installation.receiver.about(id, begun).length > 0, { begun, seconds: 5 });
  assert.notEqual(notice, undefined);
  say(`taken out of the only group of the client, with the person signed out: its live refresh token answers ${refused.body.error} after ${seconds} s, and the notice of sign-out arrives in ${notice} s`);
  await installation.move(id, "ornis-administrator");
  assert.equal((await renew(provider, read, last.body.refresh_token)).status, 200);
  say("put back in the group, that same refresh token works again");
  assert.equal((await installation.ornis("DELETE", `/api/admin/users/${id}/sessions`)).status, 204);
  assert.equal((await renew(provider, read, last.body.refresh_token)).body.error, "invalid_grant");
  say("only the end of its sessions by ornis revokes it for good");
});

prove("idp_7_4_a_reader_gets_nothing_from_a_client_of_administrators", {}, async (say) => {
  const { installation } = scene;
  const { device } = await scene.person("ornis-reader");
  for (const id of ["nucifraga-read", "nucifraga-change"]) {
    const client = installation.clients[id];
    assert.equal(await authorize(device, client, parameters(client, pkce()), { ...ALLOW, seconds: 4 }), undefined);
  }
  say("a reader: no code from either client, and no page of consent");
});

prove("idp_7_4_the_page_of_consent_and_what_the_person_takes_out", {}, async (say) => {
  const { installation, provider } = scene;
  const read = installation.clients["nucifraga-read"];
  const { device } = await scene.person("ornis-administrator");
  const proof = pkce();
  const asked = parameters(read, proof);
  assert.equal(await authorize(device, read, asked, { seconds: 4 }), undefined);
  const boxes = device.page.getByRole("checkbox");
  const names = await boxes.evaluateAll((found) => found.map((box) => box.getAttribute("aria-label") ?? document.getElementById(box.getAttribute("aria-labelledby"))?.innerText ?? ""));
  say(`the page of consent shows ${await boxes.count()} boxes, all marked: ${names.join(" | ")}`);
  assert.equal(names.length, 3);
  await boxes.nth(names.findIndex((name) => name.includes("accipiter:query"))).click();
  let code;
  device.page.on("request", (request) => {
    if (request.url().startsWith(read.redirect)) {
      code = new URL(request.url()).searchParams.get("code");
    }
  });
  assert.ok(await device.advance(ALLOW.buttons, async () => code !== undefined));
  const token = claims((await redeem(provider, read, code, proof.verifier)).body.access_token);
  say(`the person took out accipiter:query: scope says ${JSON.stringify(token.scope)}, and ornis_scopes still says ${JSON.stringify(token.ornis_scopes)}`);
  assert.ok(!token.scope.includes("accipiter:query"));
  assert.equal(token.ornis_scopes, READ);
  const more = await signIn(device, read, { scope: "openid offline_access accipiter:discover" }, { seconds: 8 });
  assert.ok(more.access_token);
  assert.equal(await authorize(device, read, parameters(read, pkce()), { seconds: 4 }), undefined);
  say("the same or fewer scopes again: no page of consent; the one that was taken out: the page again");
});

prove("acs_1_8_a_token_with_only_some_scopes_of_the_role", {}, async (say) => {
  const { installation } = scene;
  const { device } = await scene.person("ornis-administrator");
  const whole = claims((await signIn(device, installation.clients.ceyx, { scope: "openid accipiter:discover" })).access_token);
  const read = claims((await signIn(device, installation.clients["nucifraga-read"], { scope: "openid accipiter:discover" }, ALLOW)).access_token);
  assert.ok(whole.ornis_scopes.includes("accipiter:admin"));
  assert.equal(read.ornis_scopes, READ);
  say(`an administrator that asks only accipiter:discover: through ceyx, ornis_scopes has all its role; through a client whose policy publishes the second claim, ${JSON.stringify(read.ornis_scopes)}`);
});

prove("acs_3_5_a_client_that_always_asks_for_the_passkey", { timeout: 300000 }, async (say) => {
  const { installation } = scene;
  const change = installation.clients["nucifraga-change"];
  const { device } = await scene.person("ornis-administrator");
  await signOut(device);
  await signIn(device, installation.clients.ceyx);
  const before = device.authenticator.assertions;
  const token = claims((await signIn(device, change)).access_token);
  const soon = device.authenticator.assertions - before;
  // The provider may take its two instants on both sides of a second: one less, and never one more.
  assert.ok([59, 60].includes(token.exp - token.iat), `it lasts ${token.exp - token.iat} s`);
  say(`requiresReauthentication, seconds after a sign-in with the passkey on another module: asked ${soon} times`);
  assert.equal(soon, 0);
});
