// Chromium with a virtual authenticator (TST-3.3) for the invented persons.

import { chromium } from "../node_modules/playwright/index.mjs";
import { hide, pause, secret } from "./evidence.mjs";
import { Trouble } from "./trouble.mjs";

/** Chromium that trusts the leaf of `authority` by the digest of its key. */
export function launch(authority, options = []) {
  return chromium.launch({ args: [`--ignore-certificate-errors-spki-list=${authority.leafDigest}`, ...options] });
}

/** Give `page` a virtual authenticator; it counts its passkeys and the times it was asked. */
export async function addAuthenticator(context, page) {
  const session = await context.newCDPSession(page);
  await session.send("WebAuthn.enable", { enableUI: false });
  const options = { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true };
  const { authenticatorId } = await session.send("WebAuthn.addVirtualAuthenticator", { options });
  const seen = { session, authenticatorId, assertions: 0, passkeys: 0 };
  session.on("WebAuthn.credentialAsserted", () => {
    seen.assertions += 1;
  });
  session.on("WebAuthn.credentialAdded", () => {
    seen.passkeys += 1;
  });
  return seen;
}

/** One device of a person: a browser of its own with its authenticator. */
export class Device {
  static async make(browser, provider, options = {}) {
    const device = new Device();
    device.provider = provider;
    device.context = await browser.newContext({ locale: "en-US", ...options });
    device.page = await device.context.newPage();
    device.authenticator = await addAuthenticator(device.context, device.page);
    device.presses = [];
    device.trouble = new Trouble(device.page);
    return device;
  }

  /** Open `address`, or the path of the provider. An error never shows the address, which may hold a code. */
  async open(address) {
    const target = address.startsWith("/") ? `${this.provider.origin}${address}` : address;
    secret(target.match(/\/lc\/([^/?#]+)/)?.[1]);
    this.failure = undefined;
    this.trouble.forget();
    await this.page.goto(target).catch((error) => {
      // Only the word of the failure: the rest has the address.
      this.failure = String(error.message).match(/net::\w+/)?.[0];
    });
  }

  /** Press the first visible button named as one of `names`; that button, or `undefined`. */
  async press(names) {
    for (const name of names) {
      const button = this.page.getByRole("button", { name, exact: true }).first();
      // Without a limit of its own the second question waits half a minute for a button that has just gone.
      if ((await button.isVisible().catch(() => false)) && (await button.isEnabled({ timeout: 500 }).catch(() => false))) {
        const pressed = await button.click({ timeout: 2000 }).then(() => true, () => false);
        if (pressed) {
          this.presses.push(name);
          return button;
        }
      }
    }
    return undefined;
  }

  /** Press the buttons `names` as they appear until `arrived` answers true; whether it did. */
  async advance(names, arrived, seconds = 30) {
    const end = Date.now() + seconds * 1000;
    while (Date.now() < end) {
      if (await arrived()) {
        return true;
      }
      const pressed = await this.press(names);
      // As a person does, wait for what the button does and not press it again while the page works.
      // One that stays for 5 seconds, as after a refusal, is pressed again.
      const patience = Date.now() + 5000;
      while (pressed && Date.now() < Math.min(patience, end) && !(await arrived()) && (await pressed.isVisible().catch(() => false))) {
        await pause(50);
      }
      await pause(100);
    }
    return false;
  }

  /** What the page says, for an error of a test: its path and its text, never its query. */
  async shown() {
    const text = await this.page.locator("body").innerText().catch(() => "");
    if (this.failure) {
      return this.failure;
    }
    return `${new URL(this.page.url()).pathname.replace(/^\/lc\/.*/, "/lc/(hidden)")}: ${text.replace(/\s+/g, " ").slice(0, 300)}`;
  }

  /** The same, and why the page may not have shown what was waited for, with every secret hidden. */
  async explained() {
    return hide(`${await this.shown()} [${this.trouble.told()}]`);
  }

  /** Call the provider from its own page, with the session of this browser. */
  async call(method, path, body) {
    if (!this.page.url().startsWith(this.provider.origin)) {
      await this.open("/health");
    }
    return this.page.evaluate(
      async ([verb, address, sent]) => {
        const answer = await fetch(address, { method: verb, headers: sent === null ? {} : { "content-type": "application/json" }, body: sent === null ? undefined : JSON.stringify(sent) });
        const text = await answer.text();
        let parsed;
        try {
          parsed = JSON.parse(text);
        } catch {
          parsed = undefined;
        }
        return { status: answer.status, body: parsed };
      },
      [method, path, body ?? null]
    );
  }

  /** Whether this browser has a session of the provider. */
  async signedIn() {
    return (await this.call("GET", "/api/users/me")).status === 200;
  }

  close() {
    return this.context.close();
  }
}
