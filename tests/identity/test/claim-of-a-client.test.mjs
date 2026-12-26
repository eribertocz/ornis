// The scopes that a token carries are those of the role that its client asks for (ACS-1.11): each group has one claim for
// each client, and the policy of the client gives it the name that Accipiter reads.

import assert from "node:assert/strict";
import { prove } from "../lib/evidence.mjs";
import { GROUPS, done } from "../lib/preparation.mjs";
import { renew, signIn } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

/** Two invented clients that ask for different scopes, and one that asks for what only an auditor may have. */
const ASKED = {
  views: ["accipiter:discover", "accipiter:query"],
  manages: ["accipiter:discover", "accipiter:operate", "accipiter:admin"],
  audits: ["accipiter:audit"],
};
const shared = (group, client) => GROUPS[group].filter((scope) => ASKED[client].includes(scope));

const scene = stage({
  prepare: async (installation) => {
    const { provider } = installation;
    for (const [group, id] of Object.entries(installation.groups)) {
      const values = Object.keys(ASKED).map((client) => ({ key: `ornis_scopes_${client}`, value: shared(group, client).join(" ") }));
      const written = values.filter(({ value }) => value !== "");
      done(await provider.prepare("PUT", `/api/admin/custom-claims/user-group/${id}`, written), "the claims of a group");
    }
    for (const [client, scopes] of Object.entries(ASKED)) {
      const claimMappings = [
        { claimName: "groups", sourceType: "user_field", sourceValue: "groups", scope: ["openid"], accessToken: true, idToken: true, userInfo: false },
        { claimName: "ornis_scopes", sourceType: "custom_claim", sourceValue: `ornis_scopes_${client}`, scope: ["openid"], accessToken: true, idToken: false, userInfo: false },
      ];
      const policy = done(await provider.prepare("POST", "/api/admin/claim-mapping-policies", { name: `ornis-${client}`, claimMappings }), "a policy");
      await installation.addClient(client, { scopes, claimMappingPolicyId: policy.id });
    }
  },
});
const asking = (client) => ({ scope: ["openid", "offline_access", ...ASKED[client]].join(" ") });

prove("acs_1_11_the_policy_of_a_client_renames_the_claim_of_the_group", {}, async (say) => {
  const { device } = await scene.person("ornis-administrator");
  const tokens = await signIn(device, scene.installation.clients.views, asking("views"));
  const [access, identity] = [claims(tokens.access_token), claims(tokens.id_token)];
  assert.equal(access.ornis_scopes, "accipiter:discover accipiter:query");
  assert.deepEqual(access.groups, ["ornis-administrator"]);
  assert.deepEqual(identity.groups, ["ornis-administrator"]);
  assert.deepEqual([...Object.keys(access), ...Object.keys(identity)].filter((name) => name.startsWith("ornis_scopes_")), []);
  assert.equal(identity.ornis_scopes, undefined);
  say(`the claim ornis_scopes_views of the group arrives as ornis_scopes: ${JSON.stringify(access.ornis_scopes)}, no claim has its own name, and groups is in both tokens`);
});

prove("acs_1_11_two_clients_of_one_person_have_different_scopes", {}, async (say) => {
  const { installation, provider } = scene;
  const { id, device } = await scene.person("ornis-administrator");
  const tokens = {};
  for (const client of ["views", "manages"]) {
    tokens[client] = await signIn(device, installation.clients[client], asking(client));
  }
  for (const group of Object.keys(GROUPS)) {
    await installation.move(id, group);
    for (const client of ["views", "manages"]) {
      const renewed = await renew(provider, installation.clients[client], tokens[client].refresh_token);
      assert.equal(renewed.status, 200);
      tokens[client] = renewed.body;
      assert.equal(claims(renewed.body.access_token).ornis_scopes, shared(group, client).join(" "), `${group} in ${client}`);
    }
  }
  say("one person signed in to two clients, in each of the seven groups: each token has exactly the scopes that are of the group and of its client");
});

prove("acs_1_11_a_client_with_no_scope_of_the_role_has_no_claim", {}, async (say) => {
  const { device } = await scene.person("ornis-reader");
  const token = claims((await signIn(device, scene.installation.clients.audits, asking("audits"))).access_token);
  assert.equal(token.ornis_scopes, undefined);
  say(`a reader in the client that asks only for accipiter:audit: no claim ornis_scopes, while scope says ${JSON.stringify(token.scope)}`);
});
