// The browsers of the persons of `crates/ornis/tests/identity_flow.rs`: the test decides, with the code of
// `ornis`, and this program does in Chromium what each person does. It reads one order from each line of its
// input, a JSON object, and answers one line to each. What it receives may hold a login code: no answer
// and no error shows an address.

import { X509Certificate, createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { Device, launch } from "../lib/browser.mjs";
import { hide } from "../lib/evidence.mjs";
import { STAY } from "../lib/signin.mjs";

const [leafFile, origin] = process.argv.slice(2);
const FORWARD = [...STAY, "Sign in with passkey", "Continue with passkey", "Sign in"];
const key = new X509Certificate(readFileSync(leafFile)).publicKey.export({ type: "spki", format: "der" });
const leafDigest = createHash("sha256").update(key).digest("base64");
// The provider is on this computer: no proxy of the system stands between.
for (const name of ["NO_PROXY", "no_proxy"]) {
  process.env[name] = [process.env[name], new URL(origin).hostname].filter(Boolean).join(",");
}
const browser = await launch({ leafDigest }, [`--host-resolver-rules=MAP ${new URL(origin).hostname} 127.0.0.1`]);
const devices = {};

/** Open `address` and press what the provider asks until its passkey exists; whether it does. */
async function makePasskey(device, address) {
  await device.open(address);
  const before = device.authenticator.passkeys;
  return device.advance([...STAY, "Add passkey", "Sign in"], async () => device.authenticator.passkeys > before, 20);
}

const orders = {
  /** A new device, a browser of its own with its authenticator. */
  device: async ({ name }) => {
    devices[name] = await Device.make(browser, { origin });
    return true;
  },
  /** Open the page of a link and make the passkey; whether it was made, and what was pressed. */
  enroll: async ({ name, address }) => {
    const device = devices[name];
    device.presses.length = 0;
    const made = await makePasskey(device, address);
    return { made, presses: device.presses.length, shown: made ? "" : hide(await device.shown()) };
  },
  /** Make one more passkey with the session that is open, as whoever holds that browser may. */
  "add-passkey": async ({ name, address }) => {
    // Another authenticator: one does not make a second passkey of the same person.
    const device = devices[name];
    await device.authenticator.session.send("WebAuthn.removeVirtualAuthenticator", { authenticatorId: device.authenticator.authenticatorId });
    const options = { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true };
    const { authenticatorId } = await device.authenticator.session.send("WebAuthn.addVirtualAuthenticator", { options });
    device.authenticator.authenticatorId = authenticatorId;
    return makePasskey(device, address);
  },
  /** Open an authorization; the query with which the browser came back to `returns`, or null. */
  "sign-in": async ({ name, address, returns, seconds = 30 }) => {
    const device = devices[name];
    let back = null;
    const seen = (request) => {
      if (request.url().startsWith(returns)) {
        back = new URL(request.url()).search;
      }
    };
    device.page.on("request", seen);
    await device.open(address);
    await device.advance(FORWARD, async () => back !== null || device.page.url().includes("/interaction/error"), seconds);
    device.page.off("request", seen);
    return back;
  },
  /** Whether the browser has a session of the provider. */
  "signed-in": async ({ name }) => {
    // A page that still goes somewhere else is asked again once it arrived.
    await devices[name].open("/health");
    return devices[name].signedIn();
  },
};

for await (const line of createInterface({ input: process.stdin })) {
  const order = JSON.parse(line);
  let answer;
  try {
    answer = { ok: await orders[order.do](order) };
  } catch (error) {
    answer = { failed: hide(String(error.message).split("\n")[0]) };
  }
  process.stdout.write(`${JSON.stringify(answer)}\n`);
}
await browser.close();
