// The states of the pages of the people, the keys, the pause, the settings and the restore (#394). Their
// names are those of the sketch, and those of `MOVING_TASKS` need something to happen first.
import { errorExample, example } from "./invented.mjs";

const at = (time) => `2026-12-${time}:00-04:00`;
const TASK = example("getTask").task;
export const LUCIA = example("getPeople").people[2].person;
export const ELENA = example("invitePerson").person;
/** The recovery key and the check code of the invented sheet: they open nothing. */
export const SHEET = { key: example("makeRecoveryKey").groups.join(""), code: example("getBackupSettings").check_code.fingerprint };
export const NEW_CODE = { fingerprint: "7C:D8:15:A3:4E:90:B6:2F:E1:07:5B:C4:38:9D:F2:60:AC:13:8E:47:D5:7A:02:BF:69:F4:1D:86:C0:3B:52:E9", since: at("23T10:44") };

/** An error with its text, as `ornis` answers it. */
export function problemOf(code, text, parameters = {}) {
  return { ...errorExample("Failed"), status: 409, code, text, parameters };
}

/** What `ornis` gives once, after the fresh sign-in (ADM-1.8). */
export function confirmed(server, answer) {
  server.change("getSession", (session) => (session.confirmed = true));
  server.answer("takeConfirmed", { ...example("takeConfirmed"), parameters: {}, ...answer });
}

const paused = (server) =>
  server
    .change("getInstallation", (home) => {
      home.paused = { since: at("23T10:44"), started_by: { name: "Mariana Rojas", you: true } };
      for (const service of home.services.slice(0, 2)) service.state = "paused";
    })
    .change("getServices", ({ services }) => services.slice(0, 2).forEach((service) => (service.state = "paused")));

/** The file that was read, in one of its states. */
export const FILE = example("getRestoreFiles").files[0];
export const READY = {
  state: "ready", file: FILE, part: 100, problem: null,
  found: { at: FILE.at, version: "0.3.0", address: "https://cooperativa-andina.local", same_address: true, over: true, minutes: 12 },
};
export const READING = { ...READY, state: "reading", part: 40, found: null };
export const REFUSED = { ...READY, state: "refused", found: null, problem: problemOf("ORN_BKP_KEY_WRONG", "error.restore-key") };

/** The restore, with its first steps done. */
export function restoreAt(done, over = {}) {
  const task = example("startRestore");
  task.steps = task.steps.map((step, index) => ({ ...step, state: index < done ? "done" : index === done ? "running" : "waiting" }));
  return { ...task, ...over };
}
export const finishedRestore = (over = {}) => restoreAt(8, { state: "finished", seconds_left: null, ended: at("23T10:58"), ...over });
export function failedRestore(problem) {
  const task = restoreAt(2, { state: "failed", seconds_left: null, ended: at("23T10:46"), problem });
  task.steps[2].state = "failed";
  return task;
}
const everybody = () => example("getPeople").people.map(({ person, name, role, auditor }) => ({ person, name, role, auditor }));
export const question = (about, over = {}) => ({ about, people: about === "people" ? everybody() : everybody().slice(2), registering: false, ...over });
export const OUTCOME = {
  task: TASK, at: FILE.at, address: "https://cooperativa-andina.local", not_given: [], from_backup: [], archive: "ornis-archive-20261223T144500Z.age", partial: false,
};
export const UNDO = { file: OUTCOME.archive, at: at("23T10:45"), version: "0.3.0", needs_sheet: false, minutes: 12 };

const asking = (about) => (server) =>
  server.answer("getTask", restoreAt(5, { question: about })).change("getRestore", (restore) => Object.assign(restore, { task: TASK, question: question(about) }));

const nobodyArrives = () => undefined;
/** Another device reaches port 80, a minute after the page opened. */
export const arrives = (server) => server.change("getNames", (names) => (names.last_arrival = names.clock.now.replace("T10:43", "T10:44")));

/** Each state: its address and what the server answers. */
export const TASK_STORIES = {
  names: ["/address/names", nobodyArrives],
  "names-computer": ["/address/names/computer", nobodyArrives],
  "names-router": ["/address/names/router", nobodyArrives],
  "device-android": ["/address/guide", () => undefined],
  "second-passkey": ["/account/passkey", (server) => server.change("getInstallation", ({ notices }) => notices.push({
    notice: "1".repeat(32), text: "notice.second-passkey", parameters: {}, severity: "attention", place: "account", count: 1, refusable: true, reviewable: false,
  }))],
  "rotate-keys": ["/keys", () => undefined],
  "rotate-keys-done": ["/keys", (server) => server.change("getKeys", (keys) => (keys.new_code = NEW_CODE))],
  "check-code-sheet": ["/backups/check-code", () => undefined],
  "rotate-recovery": ["/keys/recovery", () => undefined],
  "rotate-recovery-key": ["/keys/recovery", (server) => confirmed(server, { operation: "makeRecoveryKey", recovery_key: example("makeRecoveryKey") })],
  pause: ["/pause", () => undefined],
  paused: ["/", paused],
  "backup-settings": ["/backups/settings", () => undefined],
  seals: ["/backups/seals", () => undefined],
  people: ["/people", () => undefined],
  "people-empty": ["/people", (server) => server.change("getPeople", (people) => Object.assign(people, { people: people.people.slice(0, 1), invitations: [] }))],
  invite: ["/people/invite", () => undefined],
  invitation: [`/people/${ELENA}/invitation`, (server) => confirmed(server, { operation: "inviteAgain", link: example("invitePerson") })],
  pending: [`/people/${ELENA}`, () => undefined],
  "change-role": [`/people/${LUCIA}`, () => undefined],
  "restore-1": ["/restore", () => undefined],
  "restore-1-failure": ["/restore", (server) => server.change("getRestore", (restore) => (restore.checked = REFUSED))],
  "restore-2": ["/restore", (server) => server.change("getRestore", (restore) => (restore.checked = READY))],
  "restore-3": [`/tasks/${TASK}`, asking("people")],
  "restore-4": [`/tasks/${TASK}`, (server) => server.answer("getTask", finishedRestore()).change("getRestore", (restore) => Object.assign(restore, { outcome: OUTCOME, undo: UNDO }))],
};

/** Presses, by its place in the page, so that the state is the same in every language. */
const press = (selector, ready) => async (page) => {
  await page.locator(selector).first().click();
  await page.locator(ready).first().waitFor();
};
const typeKey = async (page) => page.locator("textarea").first().fill(SHEET.key);
const inOrder = (...steps) => async (page, server) => {
  for (const step of steps) await step(page, server);
};
const nothing = () => undefined;
const refusedSave = (operation, problem) => (server) => server.answer(operation, { refusal: problem });

/** The states that need something to happen after the page opens. */
export const MOVING_TASKS = {
  "names-arrived": { path: "/address/names/computer", prepare: nothing, then: async (page, server) => {
    await page.locator(".command").waitFor();
    arrives(server);
    await page.locator(".arrived").waitFor({ timeout: 10_000 });
  } },
  "device-windows": { path: "/address/guide", prepare: nothing, then: press(".option:nth-child(2) input", ".numbers li:nth-child(6)") },
  "rotate-recovery-confirm": { path: "/keys/recovery", prepare: TASK_STORIES["rotate-recovery-key"][1], then: inOrder(press(".sheet ~ div .primary", ".key:not(.covered)"), press(".sheet ~ div .primary", ".slot")) },
  "invitation-enter": { path: TASK_STORIES.invitation[0], prepare: TASK_STORIES.invitation[1], then: press(".split .primary", ".arrival") },
  "invitation-away": { path: TASK_STORIES.invitation[0], prepare: TASK_STORIES.invitation[1], then: press(".option:nth-child(2) input", ".sheet") },
  "seals-failure": { path: "/backups/seals", prepare: (server) => {
    server.change("getSeals", (seals) => Object.assign(seals, { choice: "off", last: null }));
    refusedSave("chooseSeals", problemOf("ORN_BKP_SEALS_UNREACHABLE", "error.seals-unreachable"))(server);
  }, then: inOrder(press(".choice input", ".choice input:checked"), press("form .primary", ".trouble")) },
  "backup-settings-failure": { path: "/backups/settings", prepare: refusedSave("changeBackupSettings", problemOf("ORN_BKP_SPACE", "task.no-room", { needed: "6 GB", free: "2,1 GB" })), then: inOrder(press(".option:nth-child(3) input", ".option:nth-child(3) input:checked"), press("form .primary", ".trouble")) },
  "last-administrator": { path: `/people/${LUCIA}`, prepare: refusedSave("changeRole", problemOf("ORN_ACS_LAST_ADMINISTRATOR", "error.last-administrator", { name: "Mariana Rojas" })), then: inOrder(press(".choice input", ".choice input:checked"), press("form .primary", ".trouble")) },
  "lost-device": { path: `/people/${LUCIA}`, prepare: nothing, then: press(".split > :last-child section:first-child .button", "dialog[open]") },
  "remove-person": { path: `/people/${LUCIA}`, prepare: nothing, then: press(".button.danger", "dialog[open]") },
};

/** The states that the sketch does not draw. */
export const OTHER_TASKS = {
  "names-away": { path: "/address/names/router", prepare: (server) => server.change("getNames", (names) => Object.assign(names, { address: null, lines: null })), then: async (page) => page.locator("main .message").waitFor() },
  "recovery-lost": { path: "/keys/recovery", prepare: nothing, then: press("button.link", ".arrival") },
  "recovery-allowed": { path: "/keys/recovery", prepare: (server) => server.change("getKeys", ({ lost }) => (lost.allowed = true)), then: async (page) => page.locator(".arrival.arrived").waitFor() },
  "recovery-dialog": { path: "/keys/recovery", prepare: nothing, then: inOrder(typeKey, press("form .primary", "dialog[open]")) },
  "recovery-sheet": { path: "/keys/recovery", prepare: TASK_STORIES["rotate-recovery-key"][1], then: inOrder(press(".sheet ~ div .primary", ".key:not(.covered)"), press(".sheet ~ div .button", ".paper")) },
  "keys-dialog": { path: "/keys", prepare: nothing, then: inOrder(typeKey, press("form .primary", "dialog[open]")) },
  "keys-incomplete": { path: "/keys", prepare: nothing, then: press("form .primary", "[aria-invalid=true]") },
  "keys-still": { path: "/keys", prepare: (server) => server.change("getKeys", (keys) => Object.assign(keys, { new_code: NEW_CODE, still: ["domain", "company"] })), then: async (page) => page.locator(".points").waitFor() },
  "guide-only-here": { path: "/address/guide", prepare: (server) => server.change("getAddress", (address) => Object.assign(address, { devices: "only_this_computer", root: null, arrived: false })), then: async (page) => page.locator("main .message").waitFor() },
  "people-waits": { path: "/people", prepare: (server) => server.change("getPeople", ({ people, invitations }) => {
    people[1].state = "waits";
    people[2].state = "deactivated";
    people[4].state = "registering";
    invitations[0].expired = true;
  }).change("getPeople", (people) => (people.review = true)), then: async (page) => page.locator(".rows").first().waitFor() },
  "person-waits": { path: `/people/${LUCIA}`, prepare: (server) => server.change("getPeople", ({ people }) => Object.assign(people[2], { state: "waits", role: "administrator", passkeys: [] })), then: async (page) => page.locator("form").waitFor() },
  "person-gone": { path: "/people/nobody", prepare: nothing, then: async (page) => page.locator(".nothing").waitFor() },
  "invite-mail": { path: "/people/invite", prepare: (server) => server.change("getPeople", (people) => (people.mail = true)), then: inOrder(press("form .primary", "[aria-invalid=true]")) },
  "invite-only-here": { path: "/people/invite", prepare: (server) => server.change("getPeople", (people) => (people.devices = "only_this_computer")), then: async (page) => page.locator("main .message").waitFor() },
  "invitation-entered": { path: TASK_STORIES.invitation[0], prepare: (server) => {
    TASK_STORIES.invitation[1](server);
    server.change("getLinkState", (link) => (link.state = "entered"));
  }, then: async (page) => page.locator(".arrived").waitFor() },
  "invitation-gone": { path: TASK_STORIES.invitation[0], prepare: nothing, then: async (page) => page.locator("main .primary").waitFor() },
  "passkey-registered": { path: "/account/passkey", prepare: nothing, then: async (page, server) => {
    await page.locator("main .entries li").first().waitFor();
    server.change("getOwnPasskeys", (own) => own.passkeys.push(example("getPeople").people[1].passkeys[1]));
    await page.locator(".arrived").waitFor({ timeout: 10_000 });
  } },
  "folder-other": { path: "/backups/settings", prepare: (server) => server.change("getBackupSettings", (settings) => (settings.earlier = [{ label: null, place: "D:\\Ornis" }])), then: press(".choice:last-of-type input", ".field") },
  "seals-folder": { path: "/backups/seals", prepare: nothing, then: press(".choice:nth-of-type(2) input", "fieldset fieldset, .arrives fieldset") },
  "seals-dialog": { path: "/backups/seals", prepare: nothing, then: inOrder(press(".choice:nth-of-type(3) input", ".choice:nth-of-type(3) input:checked"), press("form .primary", "dialog[open]")) },
  "paused-severe": { path: "/", prepare: (server) => paused(server).change("getInstallation", ({ notices }) => notices.push({ notice: "1".repeat(32), text: "notice.recovery-key-changed", parameters: {}, severity: "severe", place: "backups", count: 1, refusable: false, reviewable: true })), then: async (page) => page.locator(".messages .message").first().waitFor() },
  "pause-already": { path: "/pause", prepare: paused, then: async (page) => page.locator(".panel").waitFor() },
  "restore-files": { path: "/restore", prepare: (server) => server.change("getRestoreFiles", ({ files }) => files.push({ ...FILE, file: "ornis-archive-20261223T144500Z.age", kind: "archive", at: at("23T10:45") })), then: press(".file + .buttons .button", ".choice") },
  "restore-none": { path: "/restore", prepare: (server) => server.change("getRestoreFiles", (files) => (files.files = [])), then: async (page) => page.locator("[role=status]").first().waitFor() },
  "restore-reading": { path: "/restore", prepare: (server) => server.change("getRestore", (restore) => (restore.checked = READING)), then: async (page) => page.getByRole("progressbar").waitFor() },
  "restore-undo": { path: "/restore", prepare: (server) => server.change("getRestore", (restore) => (restore.undo = { ...UNDO, needs_sheet: true })), then: async (page) => page.locator(".panel").waitFor() },
  "restore-running": { path: `/tasks/${TASK}`, prepare: (server) => server.answer("getTask", restoreAt(3)), then: async (page) => page.getByRole("progressbar").waitFor() },
  "restore-administrator": { path: `/tasks/${TASK}`, prepare: asking("administrator"), then: inOrder(press(".choice:last-of-type input", ".field")) },
  "restore-failed": { path: `/tasks/${TASK}`, prepare: (server) => server.answer("getTask", failedRestore(problemOf("ORN_BKP_INCOMPLETE", "error.backup-incomplete", { item: "accipiter" }))).change("getRestore", (restore) => Object.assign(restore, { checked: READY, unreadable: "accipiter" })), then: async (page) => page.locator(".button.primary, h2").last().waitFor() },
  "restore-named": { path: `/tasks/${TASK}`, prepare: (server) => server.answer("getTask", finishedRestore()).change("getRestore", (restore) => (restore.outcome = { ...OUTCOME, not_given: ["Elena Paz", "Lucía Fernández"], from_backup: ["authority", "ceyx"], partial: true })), then: async (page) => page.locator(".points").first().waitFor() },
};
