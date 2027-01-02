// The states that the sketch draws, as answers of the invented server.
import { errorExample, InventedServer, example } from "./invented.mjs";
import { MOVING_TASKS, OTHER_TASKS, TASK_STORIES } from "./story-tasks.mjs";

export const TASK = example("getTask").task;
const at = (time) => `2026-12-${time}:00-04:00`;

const notice = (over) => ({
  notice: "1".repeat(32), text: "notice.second-passkey", parameters: {}, severity: "attention", place: "account", count: 1, refusable: true, reviewable: false, ...over,
});

/** A task with its first steps done, the next running, and the others waiting. */
export function taskAt(kind, done, over = {}) {
  const source = kind === "devices" ? "openToDevices" : kind === "backup" ? "getTask" : kind === "uninstall" ? "uninstall" : "startService";
  const task = example(source);
  task.steps = task.steps.map((step, index) => ({ ...step, state: index < done ? "done" : index === done ? "running" : "waiting" }));
  return { ...task, ...over };
}

export const finishedBackup = () =>
  taskAt("backup", 5, { state: "finished", seconds_left: null, ended: at("23T10:44"), backup: { bytes: 5900000000, folder: { label: "Copias", place: "E:" } } });

/** The last backup before uninstalling, and the step that is left on a computer of `system` (ADM-8.1). */
const readyToUninstall = (system) => ({
  ...taskAt("backup", 5, { state: "finished", seconds_left: null, ended: at("23T10:44") }),
  kind: "uninstall",
  steps: [{ step: "backup", state: "done", parameters: {} }],
  last_step: { folder: { label: "Copias", place: "E:" }, system },
});

/** The way to other devices, finished, with the recommendation of the sketch. */
export function finishedDevices() {
  const task = taskAt("devices", 4, { state: "finished", seconds_left: null, ended: at("23T10:44") });
  task.steps[3] = { step: "sleep", state: "attention", parameters: { minutes: "30" } };
  return task;
}

const onlyThisComputer = (address) => {
  address.devices = "only_this_computer";
  address.root = null;
  address.arrived = false;
};

/** Each state: its address and what the server answers. The names are those of the sketch. */
export const STORIES = {
  "console-a": ["/", () => undefined],
  "console-attention": ["/", (server) => server.change("getInstallation", (home) => home.notices.push(notice()))],
  "console-severe": ["/", (server) =>
    server.change("getInstallation", (home) => {
      home.backups.last = at("20T02:30");
      home.backups.failure = { nights: 3, cause: "folder_absent" };
      home.notices.push(notice({ text: "notice.backup-failed", severity: "severe", place: "backups", count: 3, refusable: false }));
    })],
  services: ["/services", () => undefined],
  "services-attention": ["/services", (server) =>
    server.change("getServices", ({ services }) => Object.assign(services[1], { state: "attention", since: at("23T10:42") }))],
  "services-down": ["/services", (server) =>
    server.change("getServices", ({ services }) =>
      Object.assign(services[0], { state: "down", since: at("23T10:12"), cause: { kind: "ended", parameters: { code: "3", meaning: "a data file cannot be read" } } }))],
  address: ["/address", () => undefined],
  "address-names": ["/address", () => undefined],
  "address-only": ["/address", (server) => server.change("getAddress", onlyThisComputer)],
  "open-to-devices": ["/address/devices", (server) => server.change("getAddress", onlyThisComputer)],
  "open-to-devices-done": [`/tasks/${TASK}`, (server) =>
    server.answer("getTask", finishedDevices()).change("getAddress", (address) => (address.arrived = false))],
  backups: ["/backups", () => undefined],
  "backups-empty": ["/backups", (server) =>
    server.change("getBackups", (backups) => {
      backups.kept = [];
      backups.summary.last = null;
      backups.test = { state: "never", at: null };
    })],
  record: ["/record", () => undefined],
  versions: ["/versions", () => undefined],
  "other-tasks": ["/other-tasks", () => undefined],
  diagnostic: ["/other-tasks/report", () => undefined],
  task: [`/tasks/${TASK}`, () => undefined],
  "task-finished": [`/tasks/${TASK}`, (server) => server.answer("getTask", finishedBackup())],
  "uninstall-last-step": [`/tasks/${TASK}`, (server) => server.answer("getTask", readyToUninstall("windows"))],
  "uninstall-last-step-linux": [`/tasks/${TASK}`, (server) => server.answer("getTask", readyToUninstall("linux"))],
  "loading-failed": ["/", (server) => server.refuse("getInstallation", "Failed")],
  "session-ended": ["/", (server) => server.refuse("getSession", "SignInRequired")],
  "not-administrator": ["/", (server) =>
    server.change("getSession", (session) => Object.assign(session, { name: "Joaquín Vega", roles: ["reader"] }))],
  ...TASK_STORIES,
};

/**
 * Cuts the connection of a page that has its typeface whole: a file cut on its way is a complaint of
 * the browser about the test, and not about the console.
 */
export async function cutFrom(page, server) {
  await page.evaluate(() => Promise.all([...document.fonts].map((face) => face.load())));
  server.cut();
}

/** The states that need something to happen after the page opens, as steps of a test. */
export const LIVE_STORIES = {
  "task-connection-lost": { path: `/tasks/${TASK}`, prepare: () => undefined, then: async (page, server) => {
    await page.getByRole("progressbar").waitFor();
    await cutFrom(page, server);
    await page.locator(".message.warning").waitFor();
  } },
  busy: { path: "/backups", prepare: (server) => server.refuse("startBackup", "Busy"), then: async (page) => {
    await page.locator(".panel button.primary").click();
    await page.locator(".trouble").waitFor();
  } },
  loading: { path: "/", prepare: (server) => server.slow("getInstallation", 20_000), then: async (page) => {
    await page.locator(".waiting .home").waitFor();
  } },
  ...MOVING_TASKS,
};

const press = (selector) => async (page) => page.locator(selector).first().click();
const dialog = (...presses) => async (page) => {
  for (const one of presses) await one(page);
  await page.locator("dialog[open]").waitFor();
};
const account = press(".top .account");
const altered = (server) => server.change("getRecord", (record) => (record.altered = 57));
const failedTask = (state) => (server) => {
  const task = taskAt("backup", 2, { state, seconds_left: null, ended: at("23T10:44"), problem: state === "failed" ? errorExample("Failed") : null });
  task.steps[2].state = "failed";
  server.answer("getTask", task);
};
const still = async (page) => page.locator("h1").waitFor();

/** The states that the sketch does not draw: they pass the same tests as the others. */
export const OTHER_STORIES = {
  "home-unknown": { path: "/", prepare: (server) => server.change("getInstallation", (home) => (home.checked = at("23T10:21"))), then: async (page) => page.locator(".seal.unknown .icon").waitFor() },
  "home-attention": { path: "/", prepare: (server) => server.change("getInstallation", (home) => (home.certificate = "attention")), then: async (page) => page.locator(".seal.attention").waitFor() },
  "order-not-arrived": { path: "/", prepare: (server) => server.lose("startBackup", "before"), then: async (page) => {
    await page.locator(".card button").first().click();
    await page.locator(".trouble").waitFor();
  } },
  "session-failed": { path: "/", prepare: (server) => server.refuse("getSession", "Failed"), then: async (page) => page.locator(".message.negative").waitFor() },
  "signing-out": { path: "/", prepare: (server) => server.refuse("signOut", "Failed"), then: async (page) => {
    await account(page);
    await page.locator("dialog .buttons button").last().click();
    await page.locator(".still").waitFor();
  } },
  "account-dialog": { path: "/", prepare: () => undefined, then: dialog(account) },
  "uninstall-dialog": { path: "/other-tasks", prepare: () => undefined, then: dialog(press("main button.row")) },
  "devices-dialog": { path: "/address/devices", prepare: (server) => server.change("getAddress", onlyThisComputer), then: dialog(press("main button.primary")) },
  "pause-dialog": { path: "/backups", prepare: (server) => server.change("getBackups", ({ summary }) => (summary.pause = { minutes: 4 })), then: dialog(press(".panel button.primary")) },
  "review-dialog": { path: "/record", prepare: altered, then: dialog(press(".message button.primary")) },
  "record-altered": { path: "/record", prepare: altered, then: async (page) => page.locator(".message.negative").waitFor() },
  "record-auditor": { path: "/record", prepare: (server) => server.change("getSession", (session) => (session.roles = ["auditor"])), then: async (page) => page.locator(".entries").first().waitFor() },
  "devices-running": { path: `/tasks/${TASK}`, prepare: (server) => server.answer("getTask", taskAt("devices", 1)).change("getAddress", onlyThisComputer), then: async (page) => page.getByRole("progressbar").waitFor() },
  "missing-page": { path: "/nowhere", prepare: () => undefined, then: still },
  "task-failed": { path: `/tasks/${TASK}`, prepare: failedTask("failed"), then: async (page) => page.locator(".message.negative").waitFor() },
  "task-unsettled": { path: `/tasks/${TASK}`, prepare: failedTask("unsettled"), then: async (page) => page.locator(".message.negative").waitFor() },
  toast: { path: "/", prepare: STORIES["console-attention"][1], then: async (page) => {
    await page.locator(".message .button.ghost").click();
    await page.locator(".toast .buttons").waitFor();
  } },
  ...OTHER_TASKS,
};

/** Every state that something must happen to reach. */
export const MOVING = { ...LIVE_STORIES, ...OTHER_STORIES };

/** A server in one of the states, and the address of its page. */
export async function tell(name, folder) {
  const server = await new InventedServer(folder).start();
  const [path, prepare] = STORIES[name] ?? [MOVING[name].path, MOVING[name].prepare];
  prepare(server);
  return { server, address: server.address + path };
}
