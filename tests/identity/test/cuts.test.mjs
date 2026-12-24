// Question 10, the cuts: the program ended in the middle of each writing call, as a power cut does.
// Each round sends one kind of call for many persons at once and ends the program among them.

import assert from "node:assert/strict";
import { hide, pause, prove, secret } from "../lib/evidence.mjs";
import { inParallel, isOpen, newSource, openSession, quickTokens } from "../lib/quick.mjs";
import { renew, useCode } from "../lib/signin.mjs";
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
async function cut(persons, write, { preparation = false } = {}) {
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
  const seconds = await provider.start({ preparation });
  assert.ok(provider.refusedStarts > 0, "the program started at once after its end by force");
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

prove("idp_4_8_ended_among_new_persons_and_removals", { timeout: 900000 }, async (say) => {
  const { installation, provider } = scene;
  const ornis = (...words) => installation.ornis(...words);
  const numbers = Array.from({ length: PERSONS }, (_, number) => ({ number }));
  const invited = await installation.createPerson("invited", "ornis-reader");
  await ornis("GET", "/api/admin/users");
  const codes = [];
  const made = await cut(numbers, async ({ number }) => {
    if (number % 2) {
      return ornis("POST", "/api/admin/users", { username: `half-${number}`, firstName: "half", isAdmin: false, userGroupIds: [installation.groups["ornis-reader"]] });
    }
    const answer = await ornis("POST", `${of(invited)}/one-time-access-token`, { ttl: 900 });
    if (answer.status === 201) {
      codes.push(secret(answer.body.token));
    }
    return answer;
  });
  const listed = (await ornis("GET", "/api/admin/users?search=half-&pagination[limit]=100")).body.data;
  const groups = await inParallel(listed, 4, async ({ id }) => (await read(id)).userGroups.length);
  const persons201 = count(made.statuses, (status, index) => index % 2 && status === 201);
  say(`new persons: ${persons201} answered, ${listed.length} exist, ${count(groups, (length) => length === 1)} of them with the group that the same call gave`);
  assert.ok(listed.length >= persons201);
  assert.ok(groups.every((length) => length === 1), "a person was made without the group of the same call");
  const used = await inParallel(codes, 4, async (code) => (await useCode(provider, code, { from: newSource() })).status);
  say(`login codes: ${codes.length} answered, ${count(used, (status) => status === 200)} of them work after the start`);
  assert.ok(used.every((status) => status === 200));

  const persons = await people("ornis-reader");
  const removed = await cut(persons, ({ id }) => ornis("DELETE", of(id)));
  const exist = await inParallel(persons, 4, async ({ id }) => (await ornis("GET", of(id))).status === 200);
  const alive = await inParallel(persons, 4, works);
  say(`removals: ${count(removed.statuses, (status) => status === 204)} answered, ${count(exist, (entry) => !entry)} are removed, and ${count(persons, (_, index) => !exist[index] && alive[index])} of those renew a token`);
  assert.ok(persons.every((_, index) => exist[index] || !alive[index]));
});

prove("idp_4_4_ended_among_the_calls_of_a_preparation", { timeout: 900000 }, async (say) => {
  const { installation, provider } = scene;
  await provider.stop();
  await provider.start({ preparation: true });
  const group = installation.groups["ornis-auditor"];
  const scopes = (number) => `accipiter:discover value-${number}`;
  const numbers = Array.from({ length: PERSONS }, (_, number) => ({ number }));
  const callbackURLs = [`${installation.clients.ceyx.origin}/other`];
  const made = await cut(
    numbers,
    async ({ number }) => {
      if (number % 2) {
        const claims = [{ key: "ornis_scopes", value: scopes(number) }, { key: "kept", value: "kept" }];
        return provider.prepare("PUT", `/api/admin/custom-claims/user-group/${group}`, claims);
      }
      const answer = await provider.prepare("POST", "/api/admin/clients", { id: `cut-client-${number}`, name: "cut", callbackURLs, isPublic: false, pkceEnabled: true, isGroupRestricted: true });
      secret(answer.body?.createdSecret?.secret);
      return answer;
    },
    { preparation: true }
  );
  const claims = (await provider.prepare("GET", `/api/admin/user-groups/${group}`)).body.customClaims;
  const value = claims.find((claim) => claim.key === "ornis_scopes")?.value;
  say(`the claims of one group written ${PERSONS / 2} times: ${claims.length} claims after the start, ${numbers.some(({ number }) => scopes(number) === value) ? "those of one whole call" : "not those of one call"}`);
  assert.equal(claims.length, 2);
  assert.ok(numbers.some(({ number }) => scopes(number) === value));
  const clients = await inParallel(numbers.filter(({ number }) => number % 2 === 0), 4, async ({ number }) => {
    const exists = (await provider.prepare("GET", `/api/admin/clients/cut-client-${number}`)).status === 200;
    const secrets = exists ? (await provider.prepare("GET", `/api/admin/clients/cut-client-${number}/secrets`)).body.length : 0;
    return { exists, secrets, answered: made.statuses[number] === 201 };
  });
  assert.ok(clients.every((client) => client.exists || !client.answered));
  const exist = clients.filter((client) => client.exists);
  say(`new clients: ${count(clients, (client) => client.answered)} answered, ${exist.length} exist, ${count(exist, (client) => client.secrets === 1)} of them with their secret, ${count(exist, (client) => !client.answered)} without anybody having received it`);
  assert.ok(exist.every((client) => client.secrets === 1), "a client was made without its secret");
});

prove("idp_4_7_after_a_cut_a_restore_to_a_new_folder_starts_at_once", { timeout: 300000 }, async (say) => {
  const { installation, provider } = scene;
  const { ceyx } = installation.clients;
  const id = await installation.createPerson("restored", "ornis-reader");
  const session = await openSession(installation, id);
  const tokens = await quickTokens(installation, session, ceyx);
  const code = await installation.loginCode(id, 900);
  await provider.kill();
  const refused = provider.command("import", "--path", "none.zip", "--yes");
  assert.notEqual(refused.status, 0);
  const answers = provider.restoreToNewFolder();
  assert.deepEqual(answers.map((answer) => answer.status), [0, 0], hide(answers.map((answer) => answer.said).join("")));
  const seconds = await provider.start();
  assert.equal(provider.refusedStarts, 0);
  const person = await read(id);
  assert.deepEqual([person.id, person.userGroups.map((group) => group.name).join()], [id, "ornis-reader"]);
  const seen = {
    "the session": await isOpen(provider, session),
    "the refresh token": (await renew(provider, ceyx, tokens.refresh_token)).status === 200,
    "the open login code": (await useCode(provider, code, { from: newSource() })).status === 200,
  };
  say(`export and import into a new, empty folder right after the end by force: it starts in ${seconds.toFixed(0)} s with no start refused; the person keeps its subject and its group; still good: ${JSON.stringify(seen)}`);
  assert.ok(Object.values(seen).every(Boolean), JSON.stringify(seen));
});
