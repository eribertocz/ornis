// Chromium with a virtual authenticator (TST-3.3), the root of the local authority trusted, and
// the internal names resolved to this computer.

import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";
import { CLIENT_HOST, ORIGIN, PROVIDER_HOST } from "./candidate.mjs";
import { WINDOWS } from "./program.mjs";

/** The other names P4 serves leaves for. */
export const OTHER_HOST = "other.local";

/** Trust the root `pem` for Chromium: the store of Windows, or the NSS database of the user. */
export function trustRoot(pem) {
  const file = join(tmpdir(), "ornis-practical-test-root.pem");
  writeFileSync(file, pem);
  if (WINDOWS) {
    return spawnSync("certutil", ["-addstore", "-f", "Root", file], { stdio: "ignore" }).status === 0;
  }
  const database = join(homedir(), ".pki", "nssdb");
  mkdirSync(database, { recursive: true });
  spawnSync("certutil", ["-d", `sql:${database}`, "-N", "--empty-password"], { stdio: "ignore" });
  return spawnSync("certutil", ["-d", `sql:${database}`, "-A", "-t", "C,,", "-n", "ornis-practical-test", "-i", file], { stdio: "ignore" }).status === 0;
}

/** Chromium, the names of the test resolved to this computer. */
export function launch() {
  const names = [CLIENT_HOST, PROVIDER_HOST, OTHER_HOST].map((name) => `MAP ${name} 127.0.0.1`).join(",");
  return chromium.launch({ args: [`--host-resolver-rules=${names}`] });
}

/** A new context with a virtual authenticator; it counts the assertions it makes. */
export async function personContext(browser) {
  const context = await browser.newContext();
  const page = await context.newPage();
  const session = await context.newCDPSession(page);
  await session.send("WebAuthn.enable", { enableUI: false });
  const { authenticatorId } = await session.send("WebAuthn.addVirtualAuthenticator", {
    options: { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
  const person = { context, page, session, authenticatorId, assertions: 0 };
  session.on("WebAuthn.credentialAsserted", () => {
    person.assertions += 1;
  });
  return person;
}

/** Click the first visible button or link whose name matches `pattern`; whether one was found. */
export async function clickNamed(page, pattern) {
  for (const role of ["button", "link"]) {
    const found = page.getByRole(role, { name: pattern });
    const count = await found.count();
    for (let index = 0; index < count; index += 1) {
      const candidate = found.nth(index);
      if (await candidate.isVisible().catch(() => false)) {
        await candidate.click().catch(() => undefined);
        return true;
      }
    }
  }
  return false;
}

/** The words of the buttons that move a sign-in on, on the screens of a candidate. */
export const FORWARD = /^(sign in|stay signed in|authorize|allow|continue|authenticate|log ?in|use passkey|continue with passkey|sign in with passkey|login with passkey|continue to .+|try again|accept)$/i;

/** Move the page on until its address starts with `target`, clicking the forward buttons. */
export async function followUntil(page, target, seconds = 45) {
  const end = Date.now() + seconds * 1000;
  while (Date.now() < end) {
    if (page.url().startsWith(target)) {
      await page.waitForLoadState("load").catch(() => undefined);
      return true;
    }
    const retry = await page.getByRole("button", { name: /^try again$/i }).isVisible().catch(() => false);
    if (retry) {
      await page.waitForTimeout(8000);
    }
    const clicked = await clickNamed(page, FORWARD);
    await page.waitForTimeout(clicked ? 2500 : 700);
  }
  return page.url().startsWith(target);
}

/** Sign in on the test client; the texts of its page, or `undefined`. */
export async function signInOnTestClient(person) {
  await person.page.goto(`https://${CLIENT_HOST}/`).catch(() => undefined);
  if (!(await followUntil(person.page, `https://${CLIENT_HOST}/callback`))) {
    await describe(person.page, "of a sign-in on the test client that did not end");
    return undefined;
  }
  const fields = {};
  for (const name of ["sub", "auth_time", "groups", "scope", "expires_in", "introspection"]) {
    fields[name] = await person.page.locator(`#${name}`).textContent().catch(() => null);
  }
  if (fields.sub === null) {
    const status = await person.page.evaluate(() => document.body.innerText.slice(0, 200)).catch(() => "");
    process.stderr.write(`test client callback without a result: ${status}\n`);
    return undefined;
  }
  return fields;
}

/** Write to the job log what `page` shows, the one-time token of its address hidden. */
export async function describe(page, moment) {
  const address = page.url().replace(/\/lc\/[^/?#]+/, "/lc/(token)").replace(/([?&]code=)[^&#]+/, "$1(code)");
  const text = (await page.locator("body").innerText().catch(() => "")).replace(/\s+/g, " ").slice(0, 400);
  const buttons = await page.getByRole("button").allInnerTexts().catch(() => []);
  process.stderr.write(`page ${moment}: ${address}\n  text: ${text}\n  buttons: ${buttons.join(" | ")}\n`);
}

/** Open a one-time link and move its screens on until they leave the sign-in. */
export async function useOneTimeLink(page, link) {
  const token = new URL(link).pathname.split("/").pop();
  const seen = (request) => {
    const url = new URL(request.url());
    const body = request.postData() || "";
    if (["fetch", "xhr"].includes(request.resourceType()) && url.pathname.startsWith("/api/") && token && (url.pathname.includes(token) || body.includes(token))) {
      page.oneTimeExchange = { method: request.method(), path: url.pathname.replace(token, "{token}"), body: body.replace(token, "{token}") };
    }
  };
  page.on("request", seen);
  await page.goto(link).catch(() => undefined);
  await page.waitForLoadState("networkidle").catch(() => undefined);
  for (let step = 0; step < 6 && page.url().includes("/login"); step += 1) {
    await clickNamed(page, FORWARD);
    await page.waitForTimeout(1500);
  }
  await page.waitForLoadState("networkidle").catch(() => undefined);
  page.off("request", seen);
  return page.oneTimeExchange;
}

/** Open a one-time link, register a passkey on the account screen; whether it was registered. */
export async function registerPasskey(person, link) {
  person.oneTimeExchange = await useOneTimeLink(person.page, link);
  await describe(person.page, "after the sign-in with the link");
  const before = await credentialCount(person);
  await clickNamed(person.page, /add passkey|register passkey|create passkey|passkey/i);
  await person.page.waitForTimeout(3000);
  await describe(person.page, "after the passkey button");
  await clickNamed(person.page, /^(save|done|continue|ok)$/i);
  return (await credentialCount(person)) > before;
}

/** The passkeys the virtual authenticator holds. */
async function credentialCount(person) {
  const { credentials } = await person.session.send("WebAuthn.getCredentials", { authenticatorId: person.authenticatorId });
  return credentials.length;
}

/** Whether the person of `context` is signed in on the candidate: its account screen opens. */
export async function signedIn(context) {
  const page = await context.newPage();
  await page.goto(`${ORIGIN}/settings/account`).catch(() => undefined);
  await page.waitForLoadState("networkidle").catch(() => undefined);
  await page.waitForTimeout(1000);
  const inside = page.url().startsWith(ORIGIN) && !page.url().includes("/login");
  await page.close();
  return inside;
}
