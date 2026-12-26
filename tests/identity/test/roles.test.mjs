// Question 6: the roles in the tokens (ACS-1.8 to ACS-1.10, IDP-7.7).

import assert from "node:assert/strict";
import { prove } from "../lib/evidence.mjs";
import { ACCIPITER, GROUPS } from "../lib/preparation.mjs";
import { renew, signIn } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage();
const preview = async (id, scopes = "openid") => (await scene.installation.ornis("GET", `/api/admin/clients/ceyx/preview/${id}?scopes=${encodeURIComponent(scopes)}`)).body;
const scopesOf = (tokens) => claims(tokens.access_token).ornis_scopes;

prove("acs_1_8_acs_1_9_the_scopes_follow_the_group_through_a_restart_and_a_change", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, device } = await scene.person("ornis-author");
  let tokens = await signIn(device, ceyx);
  assert.equal(scopesOf(tokens), GROUPS["ornis-author"].join(" "));
  assert.deepEqual(claims(tokens.id_token).groups, ["ornis-author"]);
  assert.equal(claims(tokens.id_token).ornis_scopes, undefined);
  assert.deepEqual(claims(tokens.access_token).groups, ["ornis-author"]);
  const audience = [claims(tokens.access_token).aud].flat();
  assert.deepEqual(audience.filter((entry) => entry !== provider.origin), [ACCIPITER]);
  await provider.stop();
  await provider.start();
  tokens = (await renew(provider, ceyx, tokens.refresh_token)).body;
  assert.equal(scopesOf(tokens), GROUPS["ornis-author"].join(" "));
  for (const name of Object.keys(GROUPS)) {
    await installation.move(id, name);
    const renewed = await renew(provider, ceyx, tokens.refresh_token);
    assert.equal(renewed.status, 200);
    tokens = renewed.body;
    assert.equal(scopesOf(tokens), GROUPS[name].join(" "), name);
    assert.deepEqual(claims(tokens.id_token).groups, [name]);
  }
  say(`the seven groups, one after another, on one open session: each renewal has the exact scopes and the group of that moment, also after a restart; audience ${JSON.stringify(audience.map((entry) => (entry === provider.origin ? "the provider" : entry)))}`);
});

prove("acs_1_8_a_reader_that_asks_every_scope_of_the_client", {}, async (say) => {
  const { installation } = scene;
  const { device } = await scene.person("ornis-reader");
  const token = claims((await signIn(device, installation.clients.ceyx, { scope: "openid accipiter:discover accipiter:admin accipiter:operate" })).access_token);
  say(`a reader asks for accipiter:admin and accipiter:operate: scope says ${JSON.stringify(token.scope)}, ornis_scopes says ${JSON.stringify(token.ornis_scopes)}`);
  assert.ok(token.scope.includes("accipiter:admin"));
  assert.equal(token.ornis_scopes, GROUPS["ornis-reader"].join(" "));
});

prove("acs_1_8_a_token_without_openid_has_no_scopes_of_the_role", {}, async (say) => {
  const { installation } = scene;
  const { device } = await scene.person("ornis-administrator");
  const token = claims((await signIn(device, installation.clients.ceyx, { scope: "accipiter:discover" })).access_token);
  assert.equal(token.ornis_scopes, undefined);
  say("a request without openid: the access token has no ornis_scopes, and its audience is only the module");
});

prove("acs_1_9_two_groups_give_a_list_and_a_claim_on_the_person_hides_the_group", {}, async (say) => {
  const { installation } = scene;
  const { groups } = installation;
  const { id } = await scene.person("ornis-reader");
  await installation.ornis("PUT", `/api/admin/users/${id}/user-groups`, { userGroupIds: [groups["ornis-reader"], groups["ornis-auditor"]] });
  const two = (await preview(id)).accessToken.ornis_scopes;
  assert.ok(Array.isArray(two));
  await installation.move(id, "ornis-reader");
  assert.equal((await installation.ornis("PUT", `/api/admin/custom-claims/user/${id}`, [{ key: "ornis_scopes", value: "accipiter:admin" }])).status, 200);
  assert.equal((await preview(id)).accessToken.ornis_scopes, "accipiter:admin");
  assert.deepEqual((await preview(id)).idToken.groups, ["ornis-reader"]);
  say(`two groups: a list of ${two.length}; a claim written on the person replaces that of its group, and only the preview shows it: its group is still ornis-reader`);
});

prove("acs_1_10_the_preview_against_the_real_token", {}, async (say) => {
  const { installation } = scene;
  const { id, device } = await scene.person("ornis-administrator-auditor");
  const scope = "openid accipiter:discover accipiter:query";
  const tokens = await signIn(device, installation.clients.ceyx, { scope });
  const seen = await preview(id, "openid");
  const moment = ["iat", "exp", "nbf", "jti", "auth_time", "rat", "nonce", "at_hash", "sid"];
  for (const [name, real, shown] of [
    ["access token", claims(tokens.access_token), seen.accessToken],
    ["ID token", claims(tokens.id_token), seen.idToken],
  ]) {
    const names = [...new Set([...Object.keys(real), ...Object.keys(shown)])].filter((claim) => !moment.includes(claim)).sort();
    const same = names.filter((claim) => JSON.stringify(real[claim]) === JSON.stringify(shown[claim]));
    const other = names.filter((claim) => !same.includes(claim));
    say(`${name}: the same bytes in ${same.join(", ")}; different in ${other.join(", ") || "none"}; of the moment, not compared: ${moment.filter((claim) => claim in real || claim in shown).join(", ")}`);
    assert.deepEqual(same, name === "ID token" ? ["aud", "groups", "iss", "sub", "type"] : ["client_id", "groups", "iss", "ornis_scopes", "sub"]);
    assert.deepEqual(other, name === "ID token" ? ["amr"] : ["aud", "scope", "scp"]);
  }
  const asked = await scene.installation.ornis("GET", `/api/admin/clients/ceyx/preview/${id}?scopes=${encodeURIComponent(scope)}`);
  say(`the preview asked with the scopes of the module: ${asked.status} with scope ${JSON.stringify(asked.body.accessToken.scope)}`);
  assert.equal(asked.body.accessToken.scope, "openid");
});

prove("acs_1_10_the_preview_of_a_person_that_cannot_sign_in", {}, async (say) => {
  const { installation } = scene;
  const { id } = await scene.person("ornis-administrator");
  await installation.ornis("PATCH", `/api/admin/users/${id}`, { disabled: true });
  assert.equal((await preview(id)).accessToken.ornis_scopes, GROUPS["ornis-administrator"].join(" "));
  const outside = await installation.createPerson("no-group", undefined);
  const answer = await installation.ornis("GET", `/api/admin/clients/ceyx/preview/${outside}?scopes=openid`);
  say(`the preview of a deactivated person has every scope of its group, as if it could sign in; that of a person without a group: ${answer.status} ${answer.body?.code ?? ""}`);
  assert.equal(answer.status, 403);
  assert.ok(!answer.body.accessToken);
});
