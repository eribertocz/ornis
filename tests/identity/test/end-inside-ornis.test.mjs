// Question 8: how an invited person ends inside Ornis, on the browser of a phone (ACS-6.6).

import assert from "node:assert/strict";
import { CONSOLE_HOST } from "../lib/authority.mjs";
import { addAuthenticator } from "../lib/browser.mjs";
import { prove, secondsUntil, secret } from "../lib/evidence.mjs";
import { STAY, parameters, pkce, redeem, signIn, signOut } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";
import { claims } from "../lib/tokens.mjs";

const scene = stage();
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 3, userAgent: "Mozilla/5.0 (Linux; Android 16; Pixel 10) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36" };

/**
 * The invented page of a link: one button opens the page of the provider beside it; it asks
 * `ornis` until the passkey exists, closes that page and goes on to `next`.
 */
function linkPage(provider, next) {
  return `<!doctype html><meta name="viewport" content="width=device-width"><title>Ornis</title><button>Go on</button><script>
    document.querySelector("button").onclick = async () => {
      const code = await (await fetch("/link/code")).text();
      const other = window.open(${JSON.stringify(`${provider.origin}/lc/`)} + code.trim());
      while ((await (await fetch("/link/state")).text()).trim() !== "yes") await new Promise((done) => setTimeout(done, 200));
      other.close();
      location.assign(${JSON.stringify(next)});
    };
  </script>`;
}

/** Publish the page of a link of the person `id`, and what it asks `ornis`. */
function publish(id, next) {
  const { installation, provider } = scene;
  installation.site.pages.set(`${CONSOLE_HOST}/link`, () => linkPage(provider, next));
  installation.site.pages.set(`${CONSOLE_HOST}/link/code`, () => installation.loginCode(id));
  installation.site.pages.set(`${CONSOLE_HOST}/link/state`, async () => ((await installation.ornis("GET", `/api/admin/users/${id}/webauthn-credentials`)).body.length > 0 ? "yes" : "no"));
}

/** Whether nothing of `page` is wider than the screen. */
const fits = (page) => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth);

prove("acs_6_6_the_page_of_the_link_beside_that_of_the_provider_ends_inside_ornis", {}, async (say) => {
  const { installation, provider } = scene;
  const ornis = installation.clients["ornis-console"];
  const id = await installation.createPerson("invited", "ornis-reader");
  const proof = pkce();
  publish(id, `${provider.origin}/authorize?${new URLSearchParams(parameters(ornis, proof, { scope: "openid", resource: undefined }))}`);
  const phone = await scene.device(PHONE);
  await phone.open(`${ornis.origin}/link`);
  const opened = phone.context.waitForEvent("page");
  await phone.press(["Go on"]);
  const beside = await opened;
  const authenticator = await addAuthenticator(phone.context, beside);
  const link = phone.page;
  phone.page = beside;
  const wide = [];
  const seen = new Set();
  const made = await phone.advance(["Sign in", ...STAY, "Add passkey"], async () => {
    if (beside.isClosed()) {
      return true;
    }
    const path = new URL(beside.url()).pathname.replace(/^\/lc\/.*/, "/lc");
    if (!seen.has(path) && beside.url().startsWith(provider.origin)) {
      seen.add(path);
      if (!(await fits(beside).catch(() => true))) {
        wide.push(path);
      }
    }
    return false;
  });
  assert.ok(made, "the page of the provider was not closed");
  assert.equal(authenticator.passkeys, 1);
  phone.page = link;
  assert.notEqual(await secondsUntil(async () => link.url().startsWith(ornis.redirect), { seconds: 10 }), undefined);
  const code = secret(new URL(link.url()).searchParams.get("code"));
  assert.equal(phone.context.pages().length, 1);
  const tokens = await redeem(provider, ornis, code, proof.verifier);
  assert.equal(claims(tokens.body.id_token).sub, id);
  say(`on a screen of 390 px: the page of the provider was opened beside, and closed by the page of the link, which ended in Ornis with a code; pages wider than the screen: ${wide.join(", ") || "none"}`);
  say(`buttons that the person pressed: ${phone.presses.join(" > ")}: ${phone.presses.length}, and the finger once; amr of that first sign-in: ${JSON.stringify(claims(tokens.body.id_token).amr)}`);
  assert.deepEqual(wide, []);
  assert.deepEqual(phone.presses, ["Go on", "Sign in", "Stay signed in", "Add passkey"]);
});

prove("acs_6_6_without_a_page_beside_the_person_stays_in_the_provider", {}, async (say) => {
  const { installation, provider } = scene;
  const ornis = installation.clients["ornis-console"];
  const id = await installation.createPerson("alone", "ornis-reader");
  const phone = await scene.device(PHONE);
  const outside = encodeURIComponent(`${ornis.origin}/after`);
  await phone.open(`/lc/${await installation.loginCode(id)}?redirect=${outside}`);
  await phone.advance(["Sign in", ...STAY], async () => /invalid|not valid/i.test(await phone.shown()), 8);
  assert.ok(phone.page.url().startsWith(provider.origin));
  say("a code with redirect to an address of Ornis: the person is signed in and the provider refuses to go there");
  const proof = pkce();
  const inside = `/authorize?${new URLSearchParams(parameters(ornis, proof, { scope: "openid", resource: undefined }))}`;
  const other = await installation.createPerson("alone-2", "ornis-reader");
  const second = await scene.device(PHONE);
  await second.open(`/lc/${await installation.loginCode(other)}?redirect=${encodeURIComponent(inside)}`);
  const arrived = await second.advance(["Sign in", ...STAY], async () => second.page.url().startsWith(ornis.redirect), 15);
  secret(new URL(second.page.url()).searchParams.get("code"));
  assert.ok(arrived);
  assert.equal(second.authenticator.passkeys, 0);
  say("a code with redirect to its own /authorize for the console: the person ends in Ornis signed in, and was never asked for a passkey");
});

prove("acs_6_6_skip_leaves_the_person_signed_in_without_a_passkey", {}, async (say) => {
  const { installation } = scene;
  const id = await installation.createPerson("skips", "ornis-reader");
  const phone = await scene.device(PHONE);
  await phone.open(`/lc/${await installation.loginCode(id)}`);
  const skipped = await phone.advance(["Sign in", ...STAY, "Skip for now"], async () => {
    // It asks once more, in a dialog.
    await phone.page.getByRole("alertdialog").getByRole("button", { name: "Skip for now" }).click({ timeout: 200 }).catch(() => undefined);
    return new URL(phone.page.url()).pathname === "/settings/account";
  });
  assert.ok(skipped, await phone.explained());
  assert.equal(phone.authenticator.passkeys, 0);
  assert.equal(await phone.signedIn(), true);
  const token = claims((await signIn(phone, installation.clients.ceyx)).id_token);
  say(`"Skip for now": no passkey, a session of the provider, and it signs in to a module with amr ${JSON.stringify(token.amr)}`);
  assert.deepEqual(token.amr, ["otp"]);
});

prove("acs_6_6_from_then_on_one_button_and_the_finger", {}, async (say) => {
  const { installation } = scene;
  const { device } = await scene.person();
  await signOut(device);
  device.presses = [];
  await signIn(device, installation.clients.ceyx);
  say(`a sign-in in the browser of the registration: ${device.presses.join(" > ")}`);
  assert.deepEqual(device.presses, ["Sign in with passkey"]);
});
