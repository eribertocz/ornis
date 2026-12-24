// The states that the sketch draws, as answers of the invented server.
import { InventedServer, example } from "./invented.mjs";

export const TASK = example("getTask").task;
const at = (time) => `2026-12-${time}:00-04:00`;

const notice = (over) => ({
  notice: "1".repeat(32), text: "notice.second-passkey", parameters: {}, severity: "attention", place: "account", count: 1, refusable: true, ...over,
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
  "loading-failed": ["/", (server) => server.refuse("getInstallation", "Failed")],
  "session-ended": ["/", (server) => server.refuse("getSession", "SignInRequired")],
  "not-administrator": ["/", (server) =>
    server.change("getSession", (session) => Object.assign(session, { name: "Joaquín Vega", roles: ["reader"] }))],
};

/** The states that need something to happen after the page opens, as steps of a test. */
export const LIVE_STORIES = {
  "task-connection-lost": { path: `/tasks/${TASK}`, prepare: () => undefined, then: async (page, server) => {
    await page.getByRole("progressbar").waitFor();
    server.cut();
    await page.locator(".message.warning").waitFor();
  } },
  busy: { path: "/backups", prepare: (server) => server.refuse("startBackup", "Busy"), then: async (page) => {
    await page.locator(".panel button.primary").click();
    await page.locator(".trouble").waitFor();
  } },
  loading: { path: "/", prepare: (server) => server.slow("getInstallation", 20_000), then: async (page) => {
    await page.locator(".waiting .home").waitFor();
  } },
};

/** A server in one of the states, and the address of its page. */
export async function tell(name, folder) {
  const server = await new InventedServer(folder).start();
  const [path, prepare] = STORIES[name] ?? [LIVE_STORIES[name].path, LIVE_STORIES[name].prepare];
  prepare(server);
  return { server, address: server.address + path };
}
