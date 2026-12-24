// Question 10, the cuts: the program ended in the middle of each writing call, as a power cut does.
// Each round sends one kind of call for many persons at once and ends the program among them.

import assert from "node:assert/strict";
import { pause, prove } from "../lib/evidence.mjs";
import { inParallel, isOpen, openSession, quickTokens } from "../lib/quick.mjs";
import { renew } from "../lib/signin.mjs";
import { stage } from "../lib/stage.mjs";

const PERSONS = 24;
const scene = stage();
const of = (id) => `/api/admin/users/${id}`;
let round = 0;

/** Persons with an open session and an offline grant on Ceyx. */
async function people(group = "ornis-administrator") {
  const { installation } = scene;
  round += 1;
  return inParallel(Array.from({ length: PERSONS }), 4, async (_, number) => {
    const session = await openSession(installation, await installation.createPerson(`cut-${round}-${number}`, group));
    const tokens = await quickTokens(installation, session, installation.clients.ceyx);
    return { ...session, refresh: tokens.refresh_token };
  });
}

/** Do `write` for every person at once, end the program among the answers, and start it again. */
async function cut(persons, write) {
  const { provider } = scene;
  let answered = 0;
  const calls = persons.map((person) => write(person).then((answer) => {
    answered += answer.status >= 200 && answer.status < 300 ? 1 : 0;
    return answer.status;
  }));
  while (answered < PERSONS / 4) {
    await pause(0);
  }
  await provider.kill();
  const statuses = await Promise.all(calls);
  const seconds = await provider.start();
  return { statuses, seconds, refused: provider.refusedStarts };
}

const count = (list, wanted) => list.filter(wanted).length;
const read = async (id) => (await scene.installation.ornis("GET", of(id))).body;
const works = async (person) => {
  const answer = await renew(scene.provider, scene.installation.clients.ceyx, person.refresh);
  return answer.status === 200;
};

prove("idp_4_8_ended_among_changes_of_group_each_person_has_one_whole_group", { timeout: 600000 }, async (say) => {
  const { installation } = scene;
  const persons = await people();
  await installation.ornis("GET", "/api/admin/users");
  const { statuses, seconds, refused } = await cut(persons, ({ id }) => installation.ornis("PUT", `${of(id)}/user-groups`, { userGroupIds: [installation.groups["ornis-reader"]] }));
  const groups = await inParallel(persons, 4, async ({ id }) => (await read(id)).userGroups.map((group) => group.name).join());
  say(`${count(statuses, (status) => status === 200)} of ${PERSONS} answered; now ${count(groups, (name) => name === "ornis-reader")} are readers and ${count(groups, (name) => name === "ornis-administrator")} administrators`);
  say(`the program starts again ${seconds.toFixed(0)} s after its end, refusing ${refused} starts before because it believes that another one runs`);
  assert.ok(groups.every((name) => ["ornis-reader", "ornis-administrator"].includes(name)));
  persons.forEach((_, index) => assert.ok(statuses[index] !== 200 || groups[index] === "ornis-reader", "an answered change was lost"));
});

prove("idp_4_8_ended_among_deactivations_what_is_left", { timeout: 600000 }, async (say) => {
  const { installation, provider } = scene;
  const persons = await people();
  await installation.ornis("GET", "/api/admin/users");
  const { statuses } = await cut(persons, ({ id }) => installation.ornis("PATCH", of(id), { disabled: true }));
  const left = await inParallel(persons, 4, async (person) => ({ disabled: (await read(person.id)).disabled, open: await isOpen(provider, person), works: await works(person) }));
  const disabled = persons.filter((_, index) => left[index].disabled);
  assert.ok(left.every((entry) => !entry.disabled || (!entry.open && !entry.works)));
  persons.forEach((_, index) => assert.ok(statuses[index] !== 200 || left[index].disabled, "an answered change was lost"));
  const unanswered = disabled.filter((person) => statuses[persons.indexOf(person)] !== 200);
  await inParallel(disabled, 4, ({ id }) => installation.ornis("PATCH", of(id), { disabled: false }));
  const back = await inParallel(disabled, 4, async (person) => ({ open: await isOpen(provider, person), works: await works(person) }));
  say(`${count(statuses, (status) => status === 200)} of ${PERSONS} answered, ${disabled.length} are deactivated, ${unanswered.length} of them without an answer; no deactivated one has a session or a renewal`);
  say(`activated again: ${count(back, (entry) => entry.open)} have their old session and ${count(back, (entry) => entry.works)} their old refresh token`);
});

prove("idp_4_8_ended_among_the_ends_of_sessions_what_is_left", { timeout: 600000 }, async (say) => {
  const { installation, provider } = scene;
  const persons = await people();
  await installation.ornis("GET", "/api/admin/users");
  const { statuses } = await cut(persons, ({ id }) => installation.ornis("DELETE", `${of(id)}/sessions`));
  const left = await inParallel(persons, 4, async (person) => ({ open: await isOpen(provider, person), works: await works(person) }));
  const half = left.filter((entry) => entry.open !== entry.works);
  say(`${count(statuses, (status) => status === 204)} of ${PERSONS} answered; sessions still open: ${count(left, (entry) => entry.open)}; refresh tokens that still work: ${count(left, (entry) => entry.works)}; persons with only one of the two ended: ${half.length}`);
  persons.forEach((_, index) => assert.ok(statuses[index] !== 204 || (!left[index].open && !left[index].works), "an answered end was lost"));
  await inParallel(persons, 4, ({ id }) => installation.ornis("DELETE", `${of(id)}/sessions`));
  const again = await inParallel(persons, 4, async (person) => (await isOpen(provider, person)) || (await works(person)));
  assert.ok(again.every((entry) => !entry));
  say("the same call repeated after the start: nothing is left open");
});

prove("idp_4_8_ended_among_new_persons_codes_claims_and_removals", { timeout: 900000 }, async (say) => {
  const { installation } = scene;
  const ornis = (...words) => installation.ornis(...words);
  const numbers = Array.from({ length: PERSONS }, (_, number) => ({ number }));
  await ornis("GET", "/api/admin/users");
  const made = await cut(numbers, ({ number }) => ornis("POST", "/api/admin/users", { username: `half-${number}`, firstName: "half", isAdmin: false, userGroupIds: [installation.groups["ornis-reader"]] }));
  const listed = (await ornis("GET", "/api/admin/users?search=half-&pagination[limit]=100")).body.data;
  const groups = await inParallel(listed, 4, async ({ id }) => (await read(id)).userGroups.length);
  say(`new persons: ${count(made.statuses, (status) => status === 201)} answered, ${listed.length} exist, ${count(groups, (length) => length === 1)} of them with the group that the same call gave`);
  assert.ok(listed.length >= count(made.statuses, (status) => status === 201));

  const persons = await people("ornis-reader");
  const removed = await cut(persons, ({ id }) => ornis("DELETE", of(id)));
  const exist = await inParallel(persons, 4, async ({ id }) => (await ornis("GET", of(id))).status === 200);
  const alive = await inParallel(persons, 4, works);
  say(`removals: ${count(removed.statuses, (status) => status === 204)} answered, ${count(exist, (entry) => !entry)} are removed, and ${count(persons, (_, index) => !exist[index] && alive[index])} of those renew a token`);
  assert.ok(persons.every((_, index) => exist[index] || !alive[index]));

  const group = installation.groups["ornis-auditor"];
  const values = numbers.map(({ number }) => `accipiter:discover value-${number}`);
  await cut(numbers, ({ number }) => ornis("PUT", `/api/admin/custom-claims/user-group/${group}`, [{ key: "ornis_scopes", value: values[number] }, { key: "kept", value: "kept" }]));
  const claims = (await ornis("GET", `/api/admin/user-groups/${group}`)).body.customClaims;
  const whole = claims.length === 2 && values.includes(claims.find((claim) => claim.key === "ornis_scopes")?.value);
  say(`the claims of one group written ${PERSONS} times: ${claims.length} claims after the start, ${whole ? "those of one whole call" : "not those of one call"}`);
  assert.ok(whole);
});
