// Question 9, the login codes that an invitation uses (IDP-8.5): used twice, by two at once,
// expired, guessed, and what voids one.

import assert from "node:assert/strict";
import { pause, prove, secret } from "../lib/evidence.mjs";
import { useCode } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";

const scene = stage();

// Each source has five tries and then one every ten seconds, so each test has sources of its own.
let source = 10;
const another = () => {
  source += 1;
  return { from: `127.0.0.${source}` };
};
const person = (name) => scene.installation.createPerson(name, "ornis-reader");

prove("idp_8_5_a_code_is_used_once_also_by_two_at_once", {}, async (say) => {
  const { installation, provider } = scene;
  const id = await person("once");
  const code = await installation.loginCode(id);
  assert.equal((await useCode(provider, code, another())).status, 200);
  const second = await useCode(provider, code, another());
  assert.equal(second.body.code, "token_invalid_or_expired");
  const shared = await installation.loginCode(id);
  const both = await Promise.all(Array.from({ length: 8 }, () => useCode(provider, shared, another())));
  assert.equal(both.filter((answer) => answer.status === 200).length, 1);
  say(`a code used again: ${second.status} ${second.body.code}; one code used by eight at once: ${both.map((answer) => answer.status).sort().join(", ")}`);
});

prove("idp_8_5_a_code_ends_at_its_time", {}, async (say) => {
  const { installation, provider } = scene;
  const id = await person("late");
  const code = await installation.loginCode(id, 3);
  await pause(4500);
  const answer = await useCode(provider, code, another());
  assert.equal(answer.body.code, "token_invalid_or_expired");
  say(`a code of 3 seconds, after 4.5: ${answer.status} ${answer.body.code}`);
});

prove("idp_8_5_a_code_of_fifteen_minutes_or_less_has_six_characters", {}, async (say) => {
  const { installation } = scene;
  const id = await person("length");
  const lengths = {};
  for (const seconds of [60, 300, 900, 901, 3600]) {
    lengths[seconds] = (await installation.loginCode(id, seconds)).length;
  }
  assert.deepEqual(lengths, { 60: 6, 300: 6, 900: 6, 901: 12, 3600: 12 });
  const letters = new Set();
  for (let count = 0; count < 60; count += 1) {
    [...(await installation.loginCode(id, 3600))].forEach((letter) => letters.add(letter));
  }
  say(`characters of a code by its seconds: ${JSON.stringify(lengths)}; ${letters.size} different characters seen in 720, so a code of 5 minutes has about ${Math.round(6 * Math.log2(letters.size))} bits`);
});

prove("idp_8_5_a_new_code_does_not_void_the_one_before", {}, async (say) => {
  const { installation, provider } = scene;
  const id = await person("again");
  const [first, second] = [await installation.loginCode(id), await installation.loginCode(id)];
  assert.equal((await useCode(provider, second, another())).status, 200);
  assert.equal((await useCode(provider, first, another())).status, 200);
  say("two codes of one person: the new one is used, and the one before works after it");
});

prove("idp_8_5_only_the_removal_of_the_person_voids_an_open_code", {}, async (say) => {
  const { installation, provider } = scene;
  const id = await person("void");
  const open = [];
  for (let count = 0; count < 4; count += 1) {
    open.push(await installation.loginCode(id));
  }
  const of = `/api/admin/users/${id}`;
  await installation.ornis("DELETE", `${of}/sessions`);
  assert.equal((await useCode(provider, open[0], another())).status, 200);
  await installation.move(id, undefined);
  assert.equal((await useCode(provider, open[1], another())).status, 200);
  await installation.ornis("PATCH", of, { disabled: true });
  const refused = await useCode(provider, open[2], another());
  assert.equal(refused.body.code, "user_disabled");
  await installation.ornis("PATCH", of, { disabled: false });
  const after = await useCode(provider, open[2], another());
  assert.equal(after.status, 200);
  await installation.ornis("DELETE", of);
  const removed = await useCode(provider, open[3], another());
  assert.equal(removed.body.code, "token_invalid_or_expired");
  say(`an open code after its sessions were ended: 200; after the person lost its group: 200; deactivated: ${refused.status} ${refused.body.code}; activated again, the same code: ${after.status}; removed: ${removed.status}`);
});

prove("idp_8_5_a_thousand_wrong_codes", { timeout: 300000 }, async (say) => {
  const { installation, provider } = scene;
  const id = await person("guessed");
  const code = await installation.loginCode(id);
  const wrong = () => secret(Array.from({ length: 6 }, () => "abcdefghjkmnpqrstuvwxyz"[Math.floor(Math.random() * 23)]).join(""));
  const count = async (from) => {
    const statuses = {};
    for (let tried = 0; tried < 1000; tried += 50) {
      for (const answer of await Promise.all(Array.from({ length: 50 }, (_, number) => useCode(provider, wrong(), from(tried + number))))) {
        statuses[answer.status] = (statuses[answer.status] ?? 0) + 1;
      }
    }
    return statuses;
  };
  const one = another();
  const alone = await count(() => one);
  const blocked = await useCode(provider, code, one);
  const many = await count((number) => ({ from: `127.0.${1 + Math.floor(number / 250)}.${1 + (number % 250)}` }));
  say(`1 000 wrong codes from one source: ${JSON.stringify(alone)}; the right code from that source then: ${blocked.status}; 1 000 from as many sources: ${JSON.stringify(many)}`);
  assert.ok(alone[429] > 980);
  assert.equal(blocked.status, 429);
  assert.equal(many[429], undefined);
  assert.equal((await useCode(provider, code, another())).status, 200);
  say("the right code still works from another source: wrong ones do not void it");
});
