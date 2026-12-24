// Question 10, the load: 500 persons and 50 clients, and the check of ACS-1.10.

import assert from "node:assert/strict";
import { hide, prove } from "../lib/evidence.mjs";
import { GROUPS } from "../lib/preparation.mjs";
import { inParallel } from "../lib/quick.mjs";
import { stage } from "../lib/stage.mjs";

const PERSONS = 500;
const CLIENTS = 50;
const scene = stage({
  prepare: async (installation) => {
    for (let number = Object.keys(installation.clients).length + 1; number <= CLIENTS; number += 1) {
      await installation.addClient(`module-${number}`);
    }
  },
});
const names = Object.keys(GROUPS);

/** Do `work` and give its seconds. */
async function timed(work) {
  const begun = performance.now();
  await work();
  return Number(((performance.now() - begun) / 1000).toFixed(1));
}

/**
 * Call as `ornis` until the limit of calls lets it through. `refused` counts the refusals, and keeps
 * what the log of the provider says of each error of its own (500), after which the call is repeated.
 */
async function patient(refused, path, method = "GET", body = undefined) {
  for (;;) {
    const answer = await scene.installation.ornis(method, path, body);
    if (answer.status === 500) {
      await new Promise((resolve) => setTimeout(resolve, 200));
      const line = scene.provider.log.split("\n").find((entry) => entry.includes(answer.body?.request_id ?? "no identifier"));
      refused.errors.push(`${method} ${path.replace(/[0-9a-f-]{36}/g, "{id}")}: ${/error="[^"]*"/.exec(hide(line ?? ""))?.[0] ?? "nothing in the log"}`);
      assert.ok(refused.errors.length <= PERSONS / 50, refused.errors.join("; "));
      continue;
    }
    if (answer.status !== 429) {
      assert.ok(answer.status === 200 || answer.status === 201, `${method} ${path}: ${answer.status}`);
      return answer.body;
    }
    refused.count += 1;
    await new Promise((resolve) => setTimeout(resolve, 100 + 1000 * Number(answer.headers["retry-after"] ?? 0)));
  }
}

prove("acs_1_10_the_check_of_five_hundred_persons", { timeout: 900000 }, async (say) => {
  const { installation } = scene;
  const refused = { count: 0, errors: [] };
  let persons = [];
  const made = await timed(async () => {
    persons = await inParallel(Array.from({ length: PERSONS }), 4, async (_, number) => {
      const group = names[number % names.length];
      const { id } = await patient(refused, "/api/admin/users", "POST", { username: `load-${number}`, firstName: "load", isAdmin: false });
      await patient(refused, `/api/admin/users/${id}/user-groups`, "PUT", { userGroupIds: [installation.groups[group]] });
      return { id, group };
    });
  });
  say(`${PERSONS} persons made and put in a group, 1 000 calls, 4 at a time: ${made} s; refused by the limit of calls and repeated: ${refused.count}`);
  say(`errors of the provider itself (500) among them, repeated: ${refused.errors.length} ${[...new Set(refused.errors)].join("; ")}`);

  for (const width of [1, 8]) {
    refused.count = 0;
    let wrong = 0;
    const seconds = await timed(() => inParallel(persons, width, async ({ id, group }) => {
      const person = await patient(refused, `/api/admin/users/${id}`);
      const preview = await patient(refused, `/api/admin/clients/ceyx/preview/${id}?scopes=openid`);
      const same = person.isAdmin === false && person.userGroups.map((entry) => entry.name).join() === group && preview.accessToken.ornis_scopes === GROUPS[group].join(" ");
      wrong += same ? 0 : 1;
    }));
    assert.equal(wrong, 0);
    say(`the groups, the mark of administrator and the preview of each one, 1 000 calls, ${width} at a time: ${seconds} s; refused by the limit of calls and repeated: ${refused.count}`);
    assert.ok(seconds < 120);
  }

  const listed = [];
  const seconds = await timed(async () => {
    for (let page = 1; listed.length < PERSONS; page += 1) {
      const answer = await patient(refused, `/api/admin/users?pagination[page]=${page}&pagination[limit]=100`);
      assert.ok(answer.data.length > 0);
      listed.push(...answer.data);
    }
    for (const id of Object.values(installation.groups)) {
      await patient(refused, `/api/admin/user-groups/${id}`);
    }
  });
  say(`the list of all the persons with the mark, and the members and claims of the ${names.length} groups: ${seconds} s`);
});

prove("acs_1_10_the_limit_of_calls_of_one_source", {}, async (say) => {
  const { provider } = scene;
  const answers = await Promise.all(Array.from({ length: 600 }, () => provider.call("GET", "/api/signup/setup", { from: "127.8.8.8" })));
  const refused = answers.filter((answer) => answer.status === 429);
  say(`600 calls at once from one source: ${refused.length} answer 429, retry-after ${refused[0]?.headers["retry-after"]} s`);
  assert.ok(refused.length > 0);
});
