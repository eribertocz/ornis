// The sign-in of a person on an invented module: authorization code with PKCE, as the module does.

import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { hide, pause, secret } from "./evidence.mjs";
import { ACCIPITER } from "./preparation.mjs";

/** What the person presses on the pages of the provider, in the order they are looked for. */
export const STAY = ["Stay signed in"];
export const LEAVE = ["Don’t stay signed in"];
const FORWARD = ["Sign in with passkey", "Continue with passkey", "Sign in"];

/** A PKCE verifier with its challenge. */
export function pkce() {
  const verifier = secret(randomBytes(32).toString("base64url"));
  return { verifier, challenge: createHash("sha256").update(verifier).digest("base64url") };
}

/** The parameters of an authorization of `client`; a value `undefined` in `changes` leaves one out. */
export function parameters(client, proof, changes = {}) {
  const all = {
    response_type: "code",
    client_id: client.id,
    redirect_uri: client.redirect,
    scope: "openid offline_access accipiter:discover accipiter:query",
    resource: ACCIPITER,
    state: secret(randomBytes(16).toString("hex")),
    nonce: randomBytes(16).toString("hex"),
    code_challenge: proof.challenge,
    code_challenge_method: "S256",
    ...changes,
  };
  return Object.fromEntries(Object.entries(all).filter(([, value]) => value !== undefined));
}

/**
 * Open an authorization in the browser of `device` and catch what comes back to the module. The
 * answer has the query of the return, or `undefined` when the provider kept the person.
 */
export async function authorize(device, client, asked, { stay = STAY, buttons = [], seconds = 30 } = {}) {
  let back;
  const seen = (request) => {
    if (request.url().startsWith(client.redirect)) {
      back = new URL(request.url());
      secret(back.searchParams.get("code"));
    }
  };
  device.page.on("request", seen);
  await device.open(`/authorize?${new URLSearchParams(asked)}`);
  const names = [...stay, ...buttons, ...FORWARD];
  await device.advance(names, async () => back !== undefined || device.page.url().includes("/interaction/error"), seconds);
  await device.page.waitForLoadState("load").catch(() => undefined);
  device.page.off("request", seen);
  return back?.searchParams;
}

/** Exchange `code` for the tokens of `client`. */
export async function redeem(provider, client, code, verifier, changes = {}) {
  const answer = await provider.form("/api/oidc/token", { grant_type: "authorization_code", code, redirect_uri: client.redirect, client_id: client.id, code_verifier: verifier, ...changes });
  return keepTokens(answer);
}

/** Use a refresh token of `client`. */
export async function renew(provider, client, refreshToken, changes = {}) {
  return keepTokens(await provider.form("/api/oidc/token", { grant_type: "refresh_token", refresh_token: refreshToken, client_id: client.id, ...changes }));
}

function keepTokens(answer) {
  for (const name of ["access_token", "refresh_token", "id_token"]) {
    secret(answer.body?.[name]);
  }
  return answer;
}

/** Sign the person of `device` in on `client`; the tokens that the module receives. */
export async function signIn(device, client, changes = {}, options = {}) {
  const proof = pkce();
  const back = await authorize(device, client, parameters(client, proof, changes), options);
  assert.ok(back?.get("code"), `no code came back: ${back ? back.get("error") : hide(await device.shown())}`);
  const answer = await redeem(device.provider, client, back.get("code"), proof.verifier);
  assert.equal(answer.status, 200, `the code was refused: ${answer.body?.error}`);
  return answer.body;
}

/** Use a login code on the page of the provider, as an invited person does, and make a passkey. */
export async function enroll(device, code, { stay = STAY } = {}) {
  await device.open(`/lc/${code}`);
  const before = device.authenticator.passkeys;
  const made = await device.advance([...stay, "Add passkey", "Sign in"], async () => device.authenticator.passkeys > before);
  assert.ok(made, `no passkey was made: ${hide(await device.shown())}`);
  const arrived = await device.advance([], async () => device.page.url().includes("/settings/account"));
  assert.ok(arrived, `the person did not reach its account: ${hide(await device.shown())}`);
}

/** Use a login code without the page: the answer of the provider. */
export function useCode(provider, code, options) {
  return provider.call("POST", "/api/one-time-access-token", { body: { token: code }, ...options });
}

/** Sign the person out of the provider, as the button of its account does. */
export async function signOut(device) {
  assert.equal((await device.call("POST", "/api/webauthn/logout")).status, 204);
  await pause(50);
}
