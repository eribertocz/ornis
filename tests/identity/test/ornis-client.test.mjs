// Question 2: `ornis` as a client of the provider (IDP-4.8).

import assert from "node:assert/strict";
import { ADDRESSES, ASSISTANTS, RELEASE, fill } from "../lib/addresses.mjs";
import { prove, secret } from "../lib/evidence.mjs";
import { ADMINISTRATION_SCOPES, done } from "../lib/preparation.mjs";
import { pin } from "../lib/program.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage({
  prepare: async (installation) => {
    const { provider } = installation;
    scene.administrator = done(await provider.prepare("POST", "/api/admin/users", { username: "provider-administrator", firstName: "x", isAdmin: true }), "an administrator of the provider").id;
  },
});

const ids = (installation, person) => ({
  api: installation.accipiter.id,
  client: "ceyx",
  group: installation.groups["ornis-reader"],
  person,
  policy: installation.policy,
  secret: installation.administrationSecretId,
});

prove("idp_4_8_every_address_outside_its_permissions_is_refused", {}, async (say) => {
  const { installation } = scene;
  assert.equal(pin().version, RELEASE, "the addresses were read from another release");
  const person = await installation.createPerson("refusals", "ornis-reader");
  const outside = ADDRESSES.filter((address) => !ADMINISTRATION_SCOPES.includes(address.permission));
  const open = [];
  for (const address of outside) {
    const body = address.path.endsWith("/preview") ? { userId: person, scopes: ["openid"], claimMappings: [] } : {};
    const answer = await installation.ornis(address.method, fill(address, ids(installation, person)), address.method === "GET" ? undefined : body);
    const missing = answer.body?.details?.required_scope;
    if (answer.status !== 403 || !(missing === address.permission || address.path.includes("/scim/"))) {
      open.push(`${address.method} ${address.path} ${answer.status} ${missing}`);
    }
  }
  assert.deepEqual(open, []);
  say(`${outside.length} addresses outside its six permissions, of the ${ADDRESSES.length} that the code of ${RELEASE} declares under /api/admin/: 403 each`);
});

prove("idp_4_8_no_administrator_of_the_provider_is_made_or_reached", {}, async (say) => {
  const { installation, provider } = scene;
  const person = await installation.createPerson("not-raised", "ornis-reader");
  const of = (id) => `/api/admin/users/${id}`;
  const tried = {
    "create an administrator": await installation.ornis("POST", "/api/admin/users", { username: "raised", firstName: "raised", isAdmin: true }),
    "raise a person by PATCH": await installation.ornis("PATCH", of(person), { isAdmin: true }),
    "raise a person by PUT": await installation.ornis("PUT", of(person), { username: "not-raised", firstName: "x", isAdmin: true }),
    "a login code of an administrator": await installation.ornis("POST", `${of(scene.administrator)}/one-time-access-token`, { ttl: 300 }),
    "deactivate an administrator": await installation.ornis("PATCH", of(scene.administrator), { disabled: true }),
    "remove an administrator": await installation.ornis("DELETE", of(scene.administrator)),
    "end the sessions of an administrator": await installation.ornis("DELETE", `${of(scene.administrator)}/sessions`),
  };
  secret(tried["a login code of an administrator"].body?.token);
  const statuses = Object.fromEntries(Object.entries(tried).map(([name, answer]) => [name, answer.status]));
  say(`answers: ${JSON.stringify(statuses)}`);
  assert.ok(Object.values(statuses).every((status) => status === 403), JSON.stringify(statuses));
  const people = (await installation.ornis("GET", "/api/admin/users?pagination[limit]=100")).body.data;
  assert.deepEqual(people.filter((entry) => entry.isAdmin).map((entry) => entry.id), [scene.administrator]);
  assert.equal((await installation.ornis("GET", of(scene.administrator))).body.disabled, false);

  const code = await installation.loginCode(person);
  assert.equal((await provider.call("POST", "/api/one-time-access-token", { body: { token: code } })).status, 200);
});

prove("idp_4_8_its_token_has_only_its_permissions_and_lasts_five_minutes", {}, async (say) => {
  const { installation, provider } = scene;
  const answer = await installation.askToken();
  const token = claims(secret(answer.body.access_token));
  assert.equal(token.exp - token.iat, 300);
  assert.deepEqual([...token.scope.split(" ")].sort(), [...ADMINISTRATION_SCOPES].sort());
  assert.deepEqual([token.aud].flat(), [`${provider.origin}/api`]);
  for (const permission of ["clients:write", "clients:read", "config:read", "admin-access:write", "apis:write", "users:invite"]) {
    const more = await installation.askToken(`${ADMINISTRATION_SCOPES.join(" ")} ${permission}`);
    secret(more.body?.access_token);
    const given = more.status === 200 ? claims(more.body.access_token).scope.split(" ") : [];
    assert.ok(!given.includes(permission), `${permission} was given`);
    say(`a token that also asks ${permission}: ${more.status} ${more.body.error ?? "without it"}`);
  }
  const person = await provider.call("GET", "/api/users/me", { headers: { authorization: `Bearer ${answer.body.access_token}` } });
  assert.equal(person.status, 403);
});

prove("idp_4_8_a_group_changes_which_clients_it_may_use", {}, async (say) => {
  const { installation } = scene;
  const made = done(await installation.ornis("POST", "/api/admin/user-groups", { name: "outside", friendlyName: "outside" }), "a group");
  const person = await installation.createPerson("outsider", undefined);
  done(await installation.ornis("PUT", `/api/admin/users/${person}/user-groups`, { userGroupIds: [made.id] }), "its group");
  const answer = await installation.ornis("PUT", `/api/admin/user-groups/${made.id}/allowed-clients`, { clientIds: ["ceyx", "ornis-console"] });
  say(`PUT /api/admin/user-groups/{id}/allowed-clients with groups:write: ${answer.status}, and the group may now use ${answer.body?.allowedClients?.map((client) => client.id).join(", ")}`);
  assert.equal(answer.status, 200);
  assert.equal(answer.body.allowedClients.length, 2);
});

prove("idp_4_8_each_call_that_ornis_needs_works", {}, async (say) => {
  const { installation, provider } = scene;
  const group = done(await installation.ornis("POST", "/api/admin/user-groups", { name: "needed", friendlyName: "needed" }), "a group").id;
  const person = await installation.createPerson("needed", "ornis-reader");
  const bodies = {
    "PUT /api/admin/custom-claims/user/{person}": [],
    "PUT /api/admin/custom-claims/user-group/{group}": [{ key: "ornis_scopes", value: "accipiter:discover" }],
    "POST /api/admin/users": { username: "needed-2", firstName: "needed", isAdmin: false },
    "PATCH /api/admin/users/{person}": { firstName: "changed" },
    "PUT /api/admin/users/{person}": { username: "needed", firstName: "needed", isAdmin: false },
    "PUT /api/admin/users/{person}/user-groups": { userGroupIds: [group] },
    "POST /api/admin/users/{person}/one-time-access-token": { ttl: 300 },
    "POST /api/admin/user-groups": { name: "needed-2", friendlyName: "needed-2" },
    "PATCH /api/admin/user-groups/{group}": { friendlyName: "changed" },
    "PUT /api/admin/user-groups/{group}": { name: "needed", friendlyName: "needed" },
    "PUT /api/admin/user-groups/{group}/allowed-clients": { clientIds: [] },
    "PUT /api/admin/user-groups/{group}/users": { userIds: [person] },
  };
  const answers = {};
  for (const address of ADDRESSES.filter((entry) => ADMINISTRATION_SCOPES.includes(entry.permission))) {
    const name = `${address.method} ${address.path}`;
    const answer = await installation.ornis(address.method, fill(address, { ...ids(installation, person), group }).replace("preview/" + person, `preview/${person}?scopes=openid`), bodies[name]);
    secret(answer.body?.token);
    answers[name] = answer.status;
  }
  const failed = Object.entries(answers).filter(([, status]) => status >= 300 || status === 0);
  say(`${Object.keys(answers).length - failed.length} of the ${Object.keys(answers).length} addresses inside its permissions answered as done; the others had nothing to act on: ${JSON.stringify(Object.fromEntries(failed))}`);
  assert.deepEqual(Object.fromEntries(failed), {
    "POST /api/admin/users/{person}/one-time-access-email": 400,
    "PUT /api/admin/users/{person}/profile-picture": 400,
    "DELETE /api/admin/users/{person}/sessions/{api}": 404,
    "DELETE /api/admin/users/{person}/webauthn-credentials/{api}": 404,
  });
  assert.equal((await provider.call("GET", "/api/admin/users")).status, 401);
});

prove("idp_4_9_the_door_for_assistants_gives_the_client_only_its_own_permissions", {}, async (say) => {
  const { installation, provider } = scene;
  await installation.ornis("GET", "/api/admin/users");
  const headers = { authorization: `Bearer ${installation.token.value}`, accept: "application/json, text/event-stream" };
  const ask = async (method, params) => {
    const answer = await provider.call("POST", ASSISTANTS, { headers, body: { jsonrpc: "2.0", id: 1, method, params } });
    const line = answer.body ? answer.text : answer.text.split("\n").find((entry) => entry.startsWith("data:"))?.slice(5);
    return { status: answer.status, result: line ? JSON.parse(line) : undefined };
  };
  const listed = await ask("tools/list", {});
  assert.equal(listed.status, 200);
  const tools = listed.result.result.tools.map((tool) => tool.name).sort();
  say(`${tools.length} tools of the door for assistants answer to its token: ${tools.join(", ")}`);
  for (const name of tools) {
    assert.ok(!/create_client|update_client|delete_client|configuration|secret/.test(name), name);
  }
});
