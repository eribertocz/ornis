// Question 9, the protocol and the pages (IDP-7.4, IDP-7.5, ACS-3.5): what an attacker tries with
// the addresses of the provider, a code, a page of another name and the header `Host`.

import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { PROVIDER_HOST } from "../lib/authority.mjs";
import { exchange } from "../lib/exchange.mjs";
import { holdsSecret, prove, secret } from "../lib/evidence.mjs";
import { authorize, parameters, pkce, redeem, renew, signIn } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage({ prepare: (installation) => installation.addClient("nucifraga") });

/** The authorization `asked` with the open session of `device`, without following what it answers. */
async function ask(device, asked) {
  const cookie = (await device.context.cookies()).map((entry) => `${entry.name}=${entry.value}`).join("; ");
  const answer = await scene.provider.call("GET", `/authorize?${new URLSearchParams(asked)}`, { headers: { cookie } });
  const location = new URL(answer.headers.location ?? "/none", scene.provider.origin);
  // The page of an error of the provider also has a `code`: the name of the error.
  const code = location.origin === scene.provider.origin ? undefined : secret(location.searchParams.get("code") ?? undefined);
  return { status: answer.status, location, code, error: location.searchParams.get("error") };
}

prove("idp_7_4_a_redirect_address_that_is_almost_the_right_one", {}, async (say) => {
  const { ceyx } = scene.installation.clients;
  const { device } = await scene.person();
  const { host, port, hostname } = new URL(ceyx.redirect);
  const almost = {
    "a final /": `${ceyx.redirect}/`,
    "a path below": `${ceyx.redirect}/more`,
    "a query": `${ceyx.redirect}?next=1`,
    "a fragment": `${ceyx.redirect}#part`,
    "capital letters in the path": ceyx.redirect.replace("signin", "SignIn"),
    "http": ceyx.redirect.replace("https:", "http:"),
    "another port": ceyx.redirect.replace(`:${port}`, `:${Number(port) + 1}`),
    "no port": ceyx.redirect.replace(`:${port}`, ""),
    "a name below": ceyx.redirect.replace("//", "//x."),
    "a name that ends the same": ceyx.redirect.replace("//", "//x"),
    "a name that begins the same": ceyx.redirect.replace(hostname, `${hostname}.example.com`),
    "a person before the name": ceyx.redirect.replace("//", `//${hostname}@example.com/`),
    "a person in the name": ceyx.redirect.replace(host, `someone@${host}`),
    "two points in the path": ceyx.redirect.replace("/signin", "/x/../signin"),
    "an encoded path": ceyx.redirect.replace("signin/return", "signin%2Freturn"),
    "a backslash": ceyx.redirect.replace("//", "//example.com\\@"),
    "the module of another client": scene.installation.clients.nucifraga.redirect,
    "nothing": undefined,
  };
  const given = {};
  for (const [name, redirect] of Object.entries(almost)) {
    const seen = await ask(device, parameters(ceyx, pkce(), { redirect_uri: redirect }));
    if (seen.code || seen.location.origin !== scene.provider.origin) {
      given[name] = `${seen.location.origin === ceyx.origin ? "the module" : seen.location.origin}${seen.location.pathname}`;
    }
  }
  say(`${Object.keys(almost).length} addresses that are almost the right one; the ones that receive a code: ${JSON.stringify(given)}`);
  // With a person before the name the code still goes to the module's own host and path.
  assert.deepEqual(given, { "a person in the name": "the module/signin/return" });
  const right = await ask(device, parameters(ceyx, pkce()));
  assert.equal(right.location.origin, ceyx.origin);
  assert.ok(right.code);
});

prove("idp_7_4_state_nonce_and_pkce_left_out_or_repeated", {}, async (say) => {
  const { ceyx } = scene.installation.clients;
  const { provider } = scene;
  const { device } = await scene.person();
  const seen = {};
  for (const [name, changes] of Object.entries({
    "no state": { state: undefined },
    "a state of 3 characters": { state: "abc" },
    "no nonce": { nonce: undefined },
    "no challenge": { code_challenge: undefined, code_challenge_method: undefined },
    "no method": { code_challenge_method: undefined },
    "the implicit flow": { response_type: "token" },
    "the implicit flow with an ID token": { response_type: "id_token" },
  })) {
    const answer = await ask(device, parameters(ceyx, pkce(), changes));
    seen[name] = answer.code ? "a code" : answer.error;
  }
  say(JSON.stringify(seen));
  assert.deepEqual(seen, {
    "no state": "invalid_state",
    "a state of 3 characters": "invalid_state",
    "no nonce": "a code",
    "no challenge": "invalid_request",
    "no method": "a code",
    "the implicit flow": "unsupported_response_type",
    "the implicit flow with an ID token": "unsupported_response_type",
  });
  const [state, nonce] = [secret(randomBytes(16).toString("hex")), randomBytes(16).toString("hex")];
  const proof = pkce();
  const [first, second] = [await ask(device, parameters(ceyx, proof, { state, nonce })), await ask(device, parameters(ceyx, proof, { state, nonce }))];
  assert.ok(first.code && second.code && first.code !== second.code);
  say("the same state, nonce and challenge in two authorizations: two codes. Only the module can see that they repeat");
  const wrong = await redeem(provider, ceyx, first.code, pkce().verifier);
  const without = await provider.form("/api/oidc/token", { grant_type: "authorization_code", code: second.code, redirect_uri: ceyx.redirect, client_id: ceyx.id });
  const right = await redeem(provider, ceyx, first.code, proof.verifier);
  secret(right.body?.access_token);
  say(`a code with another verifier: ${wrong.body.error}; without one: ${without.body.error}; the right verifier after a wrong one: ${right.status} ${right.body.error ?? ""}`);
  assert.deepEqual([wrong.body.error, without.body.error, right.status], ["invalid_grant", "invalid_grant", 200]);
});

prove("idp_7_5_the_code_of_another_client_and_a_code_used_twice", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx, nucifraga } = installation.clients;
  const { device } = await scene.person();
  const stolen = pkce();
  const code = (await ask(device, parameters(ceyx, stolen))).code;
  const other = await redeem(provider, nucifraga, code, stolen.verifier);
  const disguised = await redeem(provider, nucifraga, code, stolen.verifier, { redirect_uri: ceyx.redirect });
  say(`the code of one client redeemed by another: ${other.body.error}, and with the redirect address of the first: ${disguised.body.error}`);
  assert.deepEqual([other.body.error, disguised.body.error], ["invalid_grant", "invalid_grant"]);

  const proof = pkce();
  const once = (await ask(device, parameters(ceyx, proof))).code;
  const both = await Promise.all([redeem(provider, ceyx, once, proof.verifier), redeem(provider, ceyx, once, proof.verifier)]);
  const won = both.filter((answer) => answer.status === 200);
  assert.equal(won.length, 1);
  const refresh = await renew(provider, ceyx, won[0].body.refresh_token);
  say(`one code redeemed by two at once: ${both.map((answer) => answer.status).sort().join(" and ")}; the refresh token of the one that won then: ${refresh.status} ${refresh.body.error ?? ""}`);
  assert.equal(refresh.body.error, "invalid_grant");

  const tokens = await signIn(device, ceyx);
  assert.equal((await renew(provider, nucifraga, tokens.refresh_token)).body.error, "invalid_grant");
  const twice = await Promise.all([renew(provider, ceyx, tokens.refresh_token), renew(provider, ceyx, tokens.refresh_token)]);
  say(`one refresh token used by two at once: ${twice.map((answer) => answer.status).join(" and ")}, each with tokens of its own`);
  assert.deepEqual(twice.map((answer) => answer.status), [200, 200]);
  assert.ok(twice[0].body.refresh_token !== twice[1].body.refresh_token);
});

prove("idp_7_4_a_page_of_another_name_reaches_nothing", {}, async (say) => {
  const { installation, provider } = scene;
  const { device } = await scene.person("ornis-administrator");
  const { ceyx } = installation.clients;
  await device.open(`${ceyx.origin}/page`);
  const tries = [
    ["GET", "/api/users/me"],
    ["GET", "/api/webauthn/register/start"],
    ["POST", "/api/webauthn/logout"],
    ["DELETE", "/api/sessions"],
    ["POST", "/api/one-time-access-token"],
  ];
  const read = await device.page.evaluate(
    async ([origin, calls]) => {
      const answers = [];
      for (const [method, path] of calls) {
        const body = method === "POST" ? "{}" : undefined;
        answers.push(await fetch(`${origin}${path}`, { method, body, credentials: "include" }).then((answer) => answer.status, () => "refused by the browser"));
      }
      return answers;
    },
    [provider.origin, tries]
  );
  assert.ok(read.every((answer) => answer === "refused by the browser"), JSON.stringify(read));
  const form = async (path) => {
    await device.open(`${ceyx.origin}/page`);
    const landed = device.page.waitForResponse((response) => response.url().startsWith(`${provider.origin}${path}`));
    await device.page.evaluate(([address]) => {
      const sent = document.createElement("form");
      sent.method = "post";
      sent.action = address;
      document.body.append(sent);
      // After this call has answered, because the page leaves with the form.
      setTimeout(() => sent.submit(), 0);
    }, [`${provider.origin}${path}`]);
    const status = (await landed).status();
    await device.page.waitForURL(`${provider.origin}${path}`);
    return status;
  };
  const forms = [await form("/api/webauthn/logout"), await form("/api/one-time-access-token")];
  assert.deepEqual(forms, [403, 403]);
  await device.open("/health");
  assert.equal(await device.signedIn(), true);
  say(`a page of a module with the session of an administrator open: ${tries.length} calls, all refused by the browser; two forms: ${forms.join(", ")}; the session is still open`);
  await device.open(`${ceyx.origin}/page`);
  await device.page.evaluate((address) => {
    const frame = document.createElement("iframe");
    frame.src = address;
    document.body.append(frame);
  }, `${provider.origin}/settings/account`);
  await device.page.waitForTimeout(1500);
  const framed = device.page.frames().find((frame) => frame !== device.page.mainFrame());
  const headers = (await provider.call("GET", "/settings/account")).headers;
  say(`the account inside a frame of that page: ${framed.url().startsWith("chrome-error") ? "refused by the browser" : "shown"}; frame-ancestors: ${/frame-ancestors[^;]*/.exec(headers["content-security-policy"] ?? "")?.[0]}`);
  assert.ok(framed.url().startsWith("chrome-error"));
});

prove("idp_7_4_the_header_host_of_another_name", {}, async (say) => {
  const { provider, installation } = scene;
  const { ceyx } = installation.clients;
  const { device } = await scene.person();
  const as = (path, host = "evil.example.com", more = {}) => exchange({ host: PROVIDER_HOST, port: provider.port, ca: provider.authority.root, path, headers: { host, "x-forwarded-host": host, "x-forwarded-proto": "http", ...more } });
  const document = await as("/.well-known/openid-configuration");
  assert.equal(document.status, 200);
  assert.ok(!document.text.includes("evil.example.com"));
  assert.equal(document.body.issuer, provider.origin);
  const cookie = (await device.context.cookies()).map((entry) => `${entry.name}=${entry.value}`).join("; ");
  const proof = pkce();
  const back = new URL((await as(`/authorize?${new URLSearchParams(parameters(ceyx, proof))}`, "evil.example.com", { cookie })).headers.location);
  assert.equal(back.origin, ceyx.origin);
  const tokens = await redeem(provider, ceyx, secret(back.searchParams.get("code")), proof.verifier);
  assert.equal(claims(tokens.body.access_token).iss, provider.origin);
  const page = await as("/login");
  assert.ok(!page.text.includes("evil.example.com"));
  say(`with Host: evil.example.com the program answers (login ${page.status}), and its documents, addresses and tokens keep its own name`);
});

prove("idp_8_4_no_secret_reaches_the_log_of_the_provider", {}, async (say) => {
  const { provider } = scene;
  const { device } = await scene.person();
  const { ceyx } = scene.installation.clients;
  const tokens = await signIn(device, ceyx);
  await provider.call("GET", `/lc/${await scene.installation.loginCode(claims(tokens.id_token).sub)}`);
  assert.ok(provider.log.length > 1000);
  assert.equal(holdsSecret(provider.log), false);
  say(`${provider.log.split("\n").length} lines of the log of the provider, at its usual level: no key, code, token or secret of these tests in them`);
});

prove("idp_7_4_a_person_without_a_role_reaches_no_module", {}, async (say) => {
  const { installation } = scene;
  const { device, id } = await scene.person("ornis-reader");
  await installation.move(id, undefined);
  for (const client of Object.values(installation.clients).filter((entry) => entry.id !== "ornis-administration")) {
    const changes = client.id === "ornis-console" ? { scope: "openid", resource: undefined } : {};
    const seen = await ask(device, parameters(client, pkce(), changes));
    assert.equal(seen.code, undefined);
    assert.equal(seen.location.pathname, "/interaction/error");
    assert.equal(await authorize(device, client, parameters(client, pkce(), changes), { seconds: 3 }), undefined);
  }
  say("a person with an open session and no group gets no code from any client, and stays on a page of the provider that says so");
});
