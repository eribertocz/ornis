// Question 3: only what `ornis` uses is on, nobody administers and the page of the first
// administrator never opens (IDP-4.7, IDP-4.9, IDP-4.10).

import assert from "node:assert/strict";
import { createSocket } from "node:dgram";
import { rmSync } from "node:fs";
import { after, before } from "node:test";
import { ADDRESSES, ASSISTANTS, fill } from "../lib/addresses.mjs";
import { pause, prove, secret } from "../lib/evidence.mjs";
import { Provider } from "../lib/provider.mjs";
import { closeSetup } from "../lib/preparation.mjs";
import { redeem } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";

const scene = stage();
const setup = "/api/signup/setup";
const intruder = { username: "intruder", firstName: "intruder" };

let empty;
before(async () => {
  empty = await Provider.make();
});
after(() => empty?.remove());

prove("idp_4_7_nobody_signs_up_and_no_mail_or_device_signs_in", {}, async (say) => {
  const { provider, installation } = scene;
  const answers = {
    "an account alone": await provider.call("POST", "/api/signup", { body: intruder }),
    "an account with a token": await provider.call("POST", "/api/signup", { body: { ...intruder, token: "x".repeat(16) } }),
    "a code by mail": await provider.call("POST", "/api/one-time-access-email", { body: { email: "someone@example.com" } }),
    "a sign-in from another device": await provider.call("POST", "/api/device-login/requests", { body: {} }),
    "the device code flow": await provider.form("/api/oidc/device/authorize", { client_id: "ceyx", scope: "openid" }),
  };
  say(JSON.stringify(Object.fromEntries(Object.entries(answers).map(([name, answer]) => [name, `${answer.status} ${answer.body?.code ?? answer.body?.error}`]))));
  assert.ok(Object.values(answers).every((answer) => answer.status >= 400 && answer.status < 500));
  const people = (await installation.ornis("GET", "/api/admin/users")).body.data;
  assert.ok(!people.some((entry) => entry.username === intruder.username));
});

prove("idp_4_7_a_person_changes_nothing_of_its_account_but_its_passkeys", {}, async (say) => {
  const { device, id } = await scene.person("ornis-administrator");
  const before = (await device.call("GET", "/api/users/me")).body;
  const tries = {
    name: await device.call("PUT", "/api/users/me", { username: "other", firstName: "other", email: "other@example.com" }),
    mark: await device.call("PATCH", "/api/users/me", { isAdmin: true }),
  };
  const now = (await scene.installation.ornis("GET", `/api/admin/users/${id}`)).body;
  assert.deepEqual([now.username, now.firstName, now.email, now.isAdmin], [before.username, before.firstName, before.email, false]);
  say(`PUT /api/users/me with another name and address: ${tries.name.status}; PATCH with isAdmin: ${tries.mark.status}; neither changed anything`);
  assert.deepEqual([tries.name.status, tries.mark.status], [200, 200]);
  const key = await device.call("POST", "/api/api-keys", { name: "own", expiresAt: new Date(Date.now() + 86400000).toISOString(), scopes: ["account:read", "users:read"] });
  say(`a person who asks for a key of its own with users:read: ${key.status} ${key.body?.code ?? ""}`);
  assert.ok(key.status >= 400);
  const own = await device.call("POST", "/api/api-keys", { name: "own", expiresAt: new Date(Date.now() + 86400000).toISOString(), scopes: ["account:read"] });
  assert.equal(own.status, 201);
  say("a person makes a key of its own with account:read: 201. No setting turns the keys of persons off");
});

prove("idp_4_9_an_administrator_of_ornis_is_refused_by_every_administration_address", {}, async (say) => {
  const { installation, provider } = scene;
  const { device, id } = await scene.person("ornis-administrator");
  const values = { api: installation.accipiter.id, client: "ceyx", group: installation.groups["ornis-reader"], person: id, policy: installation.policy, secret: installation.administrationSecretId };
  const open = [];
  for (const address of [...ADDRESSES, { method: "POST", path: ASSISTANTS }, { method: "GET", path: ASSISTANTS }]) {
    const session = await device.call(address.method, fill(address, values), address.method === "GET" ? undefined : {});
    const nobody = await provider.call(address.method, fill(address, values), { body: address.method === "GET" ? undefined : {} });
    if (![401, 403].includes(session.status) || nobody.status !== 401) {
      open.push(`${address.method} ${address.path}: ${session.status}, ${nobody.status}`);
    }
  }
  assert.deepEqual(open, []);
  await device.open("/settings/admin/users");
  await device.page.waitForLoadState("networkidle").catch(() => undefined);
  assert.ok(!new URL(device.page.url()).pathname.startsWith("/settings/admin"));
  say(`${ADDRESSES.length} administration addresses and the door for assistants refuse an administrator of Ornis with its session, and somebody without one; the administration screens send it to its account`);
});

prove("idp_4_10_the_page_of_the_first_administrator_is_closed_through_restarts", {}, async (say) => {
  const { provider } = scene;
  const seen = { open: 0, closed: 0, starting: 0, none: 0 };
  let watching = true;
  const watch = (async () => {
    while (watching) {
      const answer = await provider.call("GET", setup);
      const name = { 204: "open", 404: "closed", 503: "starting", 0: "none" }[answer.status];
      seen[name] += 1;
      await pause(2);
    }
  })();
  try {
    for (const end of ["stop", "kill", "stop"]) {
      await provider[end]();
      await provider.start();
    }
  } finally {
    watching = false;
    await watch;
  }
  assert.equal(seen.open, 0);
  assert.ok(seen.closed > 0);
  assert.equal((await provider.call("POST", setup, { body: intruder })).body.code, "setup_already_completed");
  say(`asked without pause through three stops and starts: never open, closed ${seen.closed} times, 503 while it starts ${seen.starting} times`);
});

prove("idp_4_10_with_no_person_the_first_visitor_becomes_the_administrator", {}, async (say) => {
  await empty.start();
  assert.equal((await empty.call("GET", setup)).status, 204);
  const answer = await empty.call("POST", setup, { body: intruder });
  assert.equal(answer.status, 200);
  assert.equal(answer.body.isAdmin, true);
  say("with an empty database and no administration key set, POST /api/signup/setup makes the visitor an administrator of the provider: 200");
  await empty.stop();
  rmSync(empty.state, { recursive: true, force: true });
});

prove("idp_4_10_the_first_person_closes_it_and_its_removal_opens_it_again", {}, async (say) => {
  rmSync(empty.state, { recursive: true, force: true });
  await empty.start({ preparation: true });
  const id = await closeSetup(empty);
  assert.equal((await empty.call("GET", setup)).status, 404);
  assert.equal((await empty.prepare("DELETE", `/api/admin/users/${id}`)).status, 204);
  assert.equal((await empty.call("GET", setup)).status, 204);
  say("a deactivated person closes the page at once (404); when the last person is removed it opens again at once (204)");
  await closeSetup(empty);
  assert.equal((await empty.call("GET", setup)).status, 404);
});

prove("idp_4_10_two_first_visitors_at_once_make_one_administrator", {}, async (say) => {
  await empty.stop();
  rmSync(empty.state, { recursive: true, force: true });
  await empty.start({ preparation: true });
  const answers = await Promise.all([0, 1, 2, 3].map((number) => empty.call("POST", setup, { body: { username: `visitor-${number}`, firstName: "x" } })));
  const won = answers.filter((answer) => answer.status === 200).length;
  const administrators = (await empty.prepare("GET", "/api/admin/users")).body.data.filter((entry) => entry.isAdmin).length;
  say(`four first visitors at once: ${answers.map((answer) => answer.status).join(", ")}; administrators: ${administrators}`);
  assert.equal(won, 1);
  assert.equal(administrators, 1);
});

prove("idp_7_4_a_client_of_the_installation_without_pkce_is_refused", {}, async (say) => {
  const { provider, installation } = scene;
  const { ceyx } = installation.clients;
  const query = new URLSearchParams({ response_type: "code", client_id: "ceyx", redirect_uri: ceyx.redirect, scope: "openid", state: "0123456789abcdef" });
  const { device } = await scene.person();
  const cookies = (await device.context.cookies()).map((entry) => `${entry.name}=${entry.value}`).join("; ");
  const without = await provider.call("GET", `/authorize?${query}`, { headers: { cookie: cookies } });
  assert.match(without.headers.location ?? "", /error=invalid_request/);
  query.set("code_challenge", secret("a".repeat(43)));
  query.set("code_challenge_method", "plain");
  const plain = await provider.call("GET", `/authorize?${query}`, { headers: { cookie: cookies } });
  const code = secret(new URL(plain.headers.location).searchParams.get("code"));
  assert.ok(code);
  const tokens = await redeem(provider, ceyx, code, "a".repeat(43));
  assert.equal(tokens.status, 200);
  say("an authorization without PKCE: invalid_request. With the method plain, where the verifier travels in the address: a code, and its tokens");
});

prove("idp_4_7_the_program_opens_a_second_port_of_its_own", {}, async (say) => {
  await empty.stop();
  rmSync(empty.state, { recursive: true, force: true });
  const { ownPort } = empty;
  const taken = createSocket("udp4");
  await new Promise((resolve) => taken.bind(ownPort, "127.0.0.1", resolve));
  try {
    const mark = empty.log.length;
    empty.launch();
    assert.equal(await Promise.race([empty.ended, pause(30000).then(() => "running")]), true);
    assert.match(empty.log.slice(mark), /listening for peer WebTransport connections/);
  } finally {
    await new Promise((resolve) => taken.close(resolve));
  }
  await empty.start();
  say("CLUSTER_PORT, 1414 over UDP on the loopback unless it is said: when another program has it, the provider ends at its start");
});
