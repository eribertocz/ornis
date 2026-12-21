// The items the job checks on the candidate (PRT-5.1), each giving its result and its note.

import { randomBytes } from "node:crypto";
import { ORIGIN, exchange, json } from "./candidate.mjs";
import { clickNamed, personContext, useOneTimeLink, registerPasskey, signInOnTestClient, signedIn } from "./browser.mjs";
import { CLIENT_ID, REDIRECT, authorize, pathOf, refresh, tokens } from "./oidc.mjs";

const GREEN = (note = "") => ["green", note];
const YELLOW = (note) => ["yellow", note];
const RED = (note) => ["red", note];

/** M1: a passkey for `admin` through the link of PRT-3.3, then a sign-in on the test client. */
export async function m1(t) {
  if (!t.link) {
    return RED("The program printed no one-time link for the first administrator");
  }
  t.admin = await personContext(t.browser);
  t.adminLinkSignedIn = false;
  const registered = await registerPasskey(t.admin, t.link);
  t.adminLinkSignedIn = await signedIn(t.admin.context);
  if (!registered) {
    return RED("No passkey could be registered for admin through the one-time link");
  }
  t.first = await signInOnTestClient(t.admin);
  return t.first?.sub ? GREEN() : RED("The test client showed no sub after the sign-in");
}

/** M2: the discovery document and the published keys. */
export async function m2(t) {
  const issuer = t.document.issuer;
  if (issuer !== ORIGIN) {
    return RED(`The issuer is ${issuer || "missing"}, not ${ORIGIN}`);
  }
  const keys = json((await exchange({ path: pathOf(t.document.jwks_uri || `${ORIGIN}/.well-known/jwks.json`), ca: t.ca })).body);
  return keys?.keys?.length > 0 ? GREEN() : RED("The candidate publishes no signing key");
}

/** M3: the link of PRT-3.3 once, then again. */
export async function m3(t) {
  if (!t.adminLinkSignedIn) {
    return RED("The first use of the one-time link did not sign admin in");
  }
  const again = await personContext(t.browser);
  await useOneTimeLink(again.page, t.link);
  const refused = !(await signedIn(again.context));
  await again.context.close();
  return refused ? GREEN() : RED("The second use of the one-time link signed in again");
}

/** M4: `admin` in the group `ornis-test`, and a new sign-in. */
export async function m4(t) {
  const values = { username: "admin" };
  await t.administration.call("find_user", values);
  await t.administration.call("create_group", values);
  const set = await t.administration.call("set_group_users", values);
  if (set.status >= 300 || !values.user_id) {
    return RED("The group could not be given to admin through the administration interface");
  }
  const fields = await signInOnTestClient(t.admin);
  const groups = (fields?.groups || "").split(" ");
  if (!groups.includes("ornis-test")) {
    return RED("The token does not hold the group ornis-test");
  }
  return (fields.scope || "").split(" ").includes("ornis-test") ? GREEN() : YELLOW("The scope of the access token does not follow the groups");
}

/** M8 and M11: a second person invited with a one-time link and no mail server, then deactivated. */
export async function m11AndM8(t) {
  const values = { username: `person-${randomBytes(3).toString("hex")}` };
  const created = await t.administration.call("create_person", values);
  if (created.status >= 300 || !values.user_id) {
    return [RED("The second person could not be created"), RED("The second person could not be created")];
  }
  const link = await t.administration.oneTimeLink(values);
  const person = await personContext(t.browser);
  await useOneTimeLink(person.page, link);
  const invited = (await signedIn(person.context)) ? GREEN() : RED("The one-time link did not sign the second person in");
  const issued = await tokens(person.page, t.document, t.ca);
  await person.context.close();
  if (!issued?.refresh_token) {
    return [invited, RED("The second person got no refresh token")];
  }
  await t.administration.call("deactivate_user", values);
  const answer = await refresh(t.document, issued.refresh_token, t.ca);
  return [invited, answer.status === 200 && answer.body.access_token ? RED("The refresh token of the deactivated person still works") : GREEN()];
}

/** M10: the refresh token of `offline_access`. */
export async function m10(t) {
  const issued = await tokens(t.admin.page, t.document, t.ca);
  if (!issued?.refresh_token) {
    return RED("No refresh token was given with offline_access");
  }
  const answer = await refresh(t.document, issued.refresh_token, t.ca);
  return answer.status === 200 && answer.body.access_token ? GREEN() : RED("The refresh token gave no new access token");
}

/** M12: an administration key limited to people and groups, on the candidate's screens. */
export async function m12(t) {
  const page = t.admin.page;
  await page.goto(`${ORIGIN}/settings/admin/api-keys`).catch(() => undefined);
  await page.waitForTimeout(2000);
  await clickNamed(page, /add api key|create api key|add|create/i);
  await page.waitForTimeout(1500);
  const limits = await page.getByText(/scope|permission|role/i).count().catch(() => 0);
  return limits > 0
    ? YELLOW("The key screen offers limits, which the job does not set")
    : RED("The candidate has only all-or-nothing administration keys");
}

/** M13: introspection on the test client. */
export function m13(t) {
  return t.first?.introspection === "yes" ? GREEN() : YELLOW("The introspection of the candidate did not answer active for the public client");
}

/** M15: two sign-ins with `max_age=0`. */
export async function m15(t) {
  const before = t.admin.assertions;
  const first = await signInOnTestClient(t.admin);
  await t.admin.page.waitForTimeout(5000);
  const middle = t.admin.assertions;
  const second = await signInOnTestClient(t.admin);
  const asked = middle > before && t.admin.assertions > middle;
  const grows = Number(second?.auth_time) > Number(first?.auth_time);
  if (!asked) {
    return RED("The authenticator was not asked at each sign-in");
  }
  return grows ? GREEN() : RED("The auth_time did not grow between the two sign-ins");
}

/** M16: 400 failed sign-in requests and 400 wrong one-time links within 10 seconds. */
export async function m16(t) {
  const send = (path, body, method = "POST") =>
    exchange({ method, path, headers: { "content-type": "application/json" }, body, ca: t.ca }).then((answer) => answer.status);
  const linkCall = t.admin?.oneTimeExchange;
  if (!linkCall) {
    return YELLOW("The request that uses a one-time link was not seen, so wrong links could not be sent");
  }
  const signIns = Array.from({ length: 400 }, () => send("/api/webauthn/login/finish", "{}"));
  const wrongLink = () => {
    const token = randomBytes(12).toString("hex");
    return send(linkCall.path.replace("{token}", token), linkCall.body.replace("{token}", token), linkCall.method);
  };
  const links = Array.from({ length: 400 }, wrongLink);
  const [failed, wrong] = await Promise.all([Promise.all(signIns), Promise.all(links)]);
  const limited = (statuses) => statuses.filter((status) => status === 429).length;
  const counts = (statuses) => JSON.stringify(statuses.reduce((found, status) => ({ ...found, [status]: (found[status] || 0) + 1 }), {}));
  process.stderr.write(`M16 statuses: sign-ins ${counts(failed)}, one-time links ${counts(wrong)}\n`);
  if (limited(failed) > 0 && limited(wrong) > 0) {
    return GREEN();
  }
  return RED(`Answered 429: ${limited(failed)} of 400 sign-ins and ${limited(wrong)} of 400 one-time links`);
}

/** M17: a code without PKCE, and the implicit flow. */
export async function m17(t) {
  const page = t.admin.page;
  const base = { client_id: CLIENT_ID, redirect_uri: REDIRECT, scope: "openid", state: randomBytes(8).toString("hex") };
  const withoutPkce = await authorize(page, t.document.authorization_endpoint, { ...base, response_type: "code" }, 15);
  const implicit = await authorize(page, t.document.authorization_endpoint, { ...base, response_type: "token", nonce: "n" }, 15);
  const codeGiven = Boolean(withoutPkce?.query.get("code"));
  const tokenGiven = Boolean(implicit?.fragment.get("access_token") || implicit?.query.get("access_token"));
  if (codeGiven || tokenGiven) {
    return RED(codeGiven ? "A code was given without PKCE" : "An access token was given by the implicit flow");
  }
  return GREEN();
}

/** M19: the lifetime of the access token. */
export function m19(t) {
  return t.first?.expires_in === "300" ? GREEN() : RED(`The access token lasts ${t.first?.expires_in || "an unknown time"} seconds, not 300`);
}
