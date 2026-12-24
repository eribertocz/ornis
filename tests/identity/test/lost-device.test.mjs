// Question 1: one passkey of a person removed (ACS-6.4).

import assert from "node:assert/strict";
import { prove } from "../lib/evidence.mjs";
import { enroll, renew, signIn } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";

const scene = stage();

prove("acs_6_4_one_passkey_removed_leaves_the_sessions_and_the_other_passkey", {}, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const { id, device } = await scene.person();
  const other = await scene.device();
  await enroll(other, await installation.loginCode(id));
  const tokens = await signIn(device, ceyx);

  const list = `/api/admin/users/${id}/webauthn-credentials`;
  const passkeys = (await installation.ornis("GET", list)).body;
  assert.equal(passkeys.length, 2);
  say(`GET ${list.replace(id, "{id}")} gives for each passkey: ${Object.keys(passkeys[0]).sort().join(", ")}`);
  const [first] = [...passkeys].sort((a, b) => a.createdAt.localeCompare(b.createdAt));
  assert.equal((await installation.ornis("DELETE", `${list}/${first.id}`)).status, 204);

  assert.equal(await device.signedIn(), true);
  const renewed = await renew(provider, ceyx, tokens.refresh_token);
  assert.equal(renewed.status, 200);
  say("after DELETE of the passkey alone: the session of the lost device is open, and its refresh token gives new tokens");

  assert.equal((await installation.ornis("DELETE", `/api/admin/users/${id}/sessions`)).status, 204);
  assert.equal(await device.signedIn(), false);
  assert.equal((await renew(provider, ceyx, renewed.body.refresh_token)).body.error, "invalid_grant");
  say("after DELETE of the sessions: the session is closed and the refresh token answers invalid_grant");

  await assert.rejects(signIn(device, ceyx, {}, { seconds: 4 }));
  const again = await signIn(other, ceyx);
  assert.ok(again.access_token);
  say("the removed passkey opens nothing; the other one signs in");
});
