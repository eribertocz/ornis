// The job's own sign-ins, apart from the test client: an authorization started by the job whose
// callback it catches in the browser, its code exchanged by the job (M8, M10, M17).

import { createHash, randomBytes } from "node:crypto";
import { FORWARD, clickNamed, describe } from "./browser.mjs";
import { CLIENT_HOST, exchange, json } from "./candidate.mjs";

export const CLIENT_ID = "ornis-practical-test";
export const REDIRECT = `https://${CLIENT_HOST}/callback`;

/** The discovery document of the candidate. */
export async function discovery(ca) {
  const answer = await exchange({ path: "/.well-known/openid-configuration", ca });
  return { status: answer.status, document: json(answer.body) || {} };
}

/** The path of an endpoint of the candidate. */
export function pathOf(address) {
  const url = new URL(address);
  return `${url.pathname}${url.search}`;
}

/**
 * Open the authorization with `parameters` in `page`, catch the callback, and give its query and
 * fragment, or `undefined` when the candidate does not send the browser back.
 */
export async function authorize(page, endpoint, parameters, seconds = 30) {
  let caught;
  await page.route(`${REDIRECT}**`, async (route) => {
    caught = new URL(route.request().url());
    await route.fulfill({ status: 200, contentType: "text/plain", body: "" });
  });
  const address = new URL(endpoint);
  for (const [name, value] of Object.entries(parameters)) {
    address.searchParams.set(name, value);
  }
  await page.goto(address.toString()).catch(() => undefined);
  const end = Date.now() + seconds * 1000;
  while (!caught && Date.now() < end) {
    if (page.url().startsWith(REDIRECT)) {
      caught = new URL(page.url());
      break;
    }
    await clickNamed(page, FORWARD);
    await page.waitForTimeout(700);
  }
  await page.unroute(`${REDIRECT}**`);
  if (!caught) {
    await describe(page, "of an authorization of the job that did not come back");
  }
  return caught ? { query: caught.searchParams, fragment: new URLSearchParams(caught.hash.slice(1)) } : undefined;
}

/** A PKCE verifier and its challenge `S256`. */
export function pkce() {
  const verifier = randomBytes(32).toString("base64url");
  return { verifier, challenge: createHash("sha256").update(verifier).digest("base64url") };
}

/** Post the form `fields` to the endpoint `path` of the candidate. */
export async function postForm(path, fields, ca) {
  const answer = await exchange({
    method: "POST",
    path,
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams(fields).toString(),
    ca,
  });
  return { status: answer.status, body: json(answer.body) || {} };
}

/** The tokens of one sign-in of the person of `page`, with offline access. */
export async function tokens(page, document, ca) {
  const { verifier, challenge } = pkce();
  const back = await authorize(page, document.authorization_endpoint, {
    response_type: "code",
    client_id: CLIENT_ID,
    redirect_uri: REDIRECT,
    scope: "openid profile groups offline_access",
    state: randomBytes(16).toString("hex"),
    code_challenge: challenge,
    code_challenge_method: "S256",
  });
  const code = back?.query.get("code");
  if (!code) {
    process.stderr.write(`authorization: ${back ? `no code, ${back.query.get("error") || ""} ${back.query.get("error_description") || ""}` : "no callback"}\n`);
    return undefined;
  }
  const answer = await postForm(
    pathOf(document.token_endpoint),
    { grant_type: "authorization_code", code, redirect_uri: REDIRECT, client_id: CLIENT_ID, code_verifier: verifier },
    ca
  );
  if (answer.status !== 200) {
    process.stderr.write(`token endpoint: ${answer.status} ${answer.body.error || ""} ${answer.body.error_description || ""}\n`);
    return undefined;
  }
  return answer.body;
}

/** The answer to the use of a refresh token. */
export function refresh(document, refreshToken, ca) {
  return postForm(pathOf(document.token_endpoint), { grant_type: "refresh_token", refresh_token: refreshToken, client_id: CLIENT_ID }, ca);
}
