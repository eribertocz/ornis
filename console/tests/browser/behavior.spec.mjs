// What the console does with a person in front of it: tasks, connections, sessions and orders.
import { read } from "../../scripts/files.mjs";
import { expect, findings, InventedServer, overflowing, ready, say, test, THEMES } from "./support.mjs";
import { errorExample, example } from "../server/invented.mjs";
import { ELENA, LUCIA } from "../server/story-tasks.mjs";
import { cutFrom, finishedBackup, finishedDevices, TASK, taskAt } from "../server/story.mjs";

const PRODUCT = "dist";
const button = (page, key, values) => page.getByRole("button", { name: say(key, values), exact: true });
const link = (page, key) => page.getByRole("link", { name: say(key) });

/** A server prepared by the test, open at an address. */
async function start(open, path, prepare = () => undefined, folder = undefined) {
  const server = await new InventedServer(folder).start();
  prepare(server);
  await open({ server, path });
  return server;
}

const onlyHere = (server) => server.change("getAddress", (address) => Object.assign(address, { devices: "only_this_computer", root: null, arrived: false }));

test("eng_1_13 the checks of these tests find a button without a name and a text that is cut", async ({ page, open }) => {
  await open("console-a");
  await page.evaluate(() => {
    const button = document.createElement("button");
    button.className = "button";
    const wide = document.createElement("p");
    wide.append("W".repeat(400));
    wide.style.cssText = "overflow-wrap: normal";
    document.querySelector("main").append(button, wide);
  });
  expect((await findings(page)).join()).toContain("button-name");
  expect((await overflowing(page)).length).toBeGreaterThan(0);
});

test("adm_2_1 back up now begins at once, shows its progress and ends by itself", async ({ page, open }) => {
  const server = await start(open, "/", (one) => one.answer("startBackup", taskAt("backup", 0)).answer("getTask", taskAt("backup", 0)));
  await button(page, "backups.now").click();
  await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("progress.title.backup"));
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "0");
  server.tell(taskAt("backup", 3, { seconds_left: 45 }));
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "60");
  await expect(page.getByText(say("step.backup.seal"))).toBeVisible();
  server.tell(finishedBackup());
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("progress.title.backup.finished"));
  expect(server.requests("startBackup")).toHaveLength(1);
  await link(page, "backups.title").first().click();
  await expect(page).toHaveURL(/\/backups$/);
});

test("arc_3_3 a task goes on when the page is closed, and opened again it shows its progress", async ({ page, open, context }) => {
  const server = await start(open, "/", (one) => one.change("getInstallation", (home) => (home.task = taskAt("backup", 2))));
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
  const address = server.address;
  const other = await context.newPage();
  await other.goto(address);
  await other.getByRole("link", { name: say("home.see-task") }).click();
  await expect(other.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
  await other.close();
  expect(server.received.every(({ name }) => /^(get|watch)/.test(name))).toBe(true);
});

test("arc_3_3 with the connection lost the page says so, and recovers without repeating the order", async ({ page, open }) => {
  const server = await start(open, "/", (one) => one.answer("startBackup", taskAt("backup", 0)).answer("getTask", taskAt("backup", 2)));
  await button(page, "backups.now").click();
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
  await cutFrom(page, server);
  await expect(page.getByRole("heading", { name: say("lost.title") })).toBeVisible();
  await expect(page.getByText(say("console.task.last-known", { moment: "10:43 (America/La_Paz)" }))).toBeVisible();
  server.answer("getTask", taskAt("backup", 4));
  server.restore();
  await button(page, "app.retry-now").click();
  await expect(page.getByRole("heading", { name: say("lost.title") })).toHaveCount(0);
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "80");
  expect(server.requests("startBackup")).toHaveLength(1);
});

test("arc_3_3 the lost connection comes back by itself in 5 seconds", async ({ page, open }) => {
  const server = await open("task");
  await page.clock.install();
  await cutFrom(page, server);
  await expect(page.getByRole("heading", { name: say("lost.title") })).toBeVisible();
  server.restore();
  await page.clock.runFor(11_000);
  await expect(page.getByRole("heading", { name: say("lost.title") })).toHaveCount(0);
});

for (const [when, count] of [["after", 1], ["before", 0]]) {
  test(`adm_1_7 an order whose answer is lost ${when} it arrives is never sent twice`, async ({ page, open }) => {
    const server = await start(open, "/backups", (one) => one.lose("startBackup", when));
    await button(page, "backups.now").click();
    if (when === "after") await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
    else await expect(page.getByRole("heading", { name: "La orden no llegó a Ornis" })).toBeVisible();
    expect(server.requests("startBackup")).toHaveLength(count);
    expect(server.requests("getOrder")).toHaveLength(1);
  });
}

test("exp_2_2 an order that is slow shows that it is on its way within 1 second", async ({ page, open }) => {
  await start(open, "/backups", (one) => one.slow("startBackup", 1500));
  await button(page, "backups.now").click();
  await expect(button(page, "backups.now")).toHaveAttribute("aria-busy", "true", { timeout: 1000 });
  await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
});

test("exp_2_2 a page that is slow shows its shape, and says that it loads", async ({ page, open }) => {
  await open("loading");
  await expect(page.getByRole("status").filter({ hasText: say("app.loading") })).toHaveCount(1);
  await expect(page.locator(".waiting")).toHaveAttribute("inert", "");
});

test("exp_2_3 a backup that pauses the platform states it, and nothing begins before the answer", async ({ page, open }) => {
  const server = await start(open, "/backups", (one) => one.change("getBackups", ({ summary }) => (summary.pause = { minutes: 4 })));
  await button(page, "backups.now").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText(say("console.backup.pause.minutes", { minutes: 4 }));
  await dialog.getByRole("button", { name: say("app.cancel") }).click();
  expect(server.requests("startBackup")).toHaveLength(0);
  await button(page, "backups.now").click();
  await dialog.getByRole("button", { name: say("backups.now") }).click();
  await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
});

test("adm_1_8 other devices: the effect, the fresh sign-in, the task and the first device", async ({ page, open }) => {
  const server = await start(open, "/address/devices", (one) => onlyHere(one).refuse("openToDevices", "ConfirmationRequired"));
  await button(page, "address.allow").click();
  const dialog = page.getByRole("dialog", { name: say("devices.dialog-title") });
  await expect(dialog).toContainText(say("console.confirmation.sign-again"));
  await dialog.getByRole("button", { name: say("devices.dialog-ok") }).click();
  await expect(page).toHaveURL(/\/confirmation$/);
  expect(server.requests("openToDevices")).toHaveLength(1);
  // The return of the sign-in: `ornis` carried out the order and opens the page of its task.
  server.answer("getTask", taskAt("devices", 1));
  await page.goto(`${server.address}/tasks/${TASK}`);
  await expect(page.getByText(say("step.devices.firewall"))).toBeVisible();
  // The question said that Ornis stops, and its task does not say the opposite.
  await expect(page.getByText(say("console.task.close-page"))).toBeVisible();
  await expect(page.getByText(say("progress.dashboards-work"))).toHaveCount(0);
  server.change("getAddress", (address) => Object.assign(address, example("getAddress"), { arrived: false }));
  server.tell(finishedDevices());
  await expect(page.getByRole("img", { name: /QR/ })).toBeVisible();
  await expect(page.getByText(say("devices.waiting"))).toBeVisible();
  server.change("getAddress", (address) => (address.arrived = true));
  await expect(page.getByText(say("devices.arrived"))).toBeVisible({ timeout: 10_000 });
});

test("exp_1_3 a public network changes nothing, and the page says each step", async ({ page, open }) => {
  const problem = { ...errorExample("Failed"), status: 409, code: "ORN_INS_NETWORK_PUBLIC", parameters: { network: "Oficina" } };
  const failed = taskAt("devices", 0, { state: "failed", seconds_left: null, ended: "2026-12-23T10:44:00-04:00", problem });
  failed.steps[0].state = "failed";
  await start(open, `/tasks/${TASK}`, (one) => onlyHere(one).answer("getTask", failed));
  await expect(page.getByRole("heading", { name: say("devices.public", { network: "Oficina" }) })).toBeVisible();
  await expect(page.getByText("ORN_INS_NETWORK_PUBLIC")).toBeVisible();
  await expect(link(page, "devices.public-settings")).toHaveAttribute("href", /^ms-settings:/);
  await button(page, "devices.check-again").click();
  await expect(page.getByRole("dialog")).toBeVisible();
});

test("exp_3_1 the console works under every header of its server", async ({ page, open }) => {
  const server = await new InventedServer(PRODUCT, true).start();
  const [response] = await Promise.all([page.waitForResponse(`${server.address}/`), open({ server, path: "/" })]);
  expect(response.headers()).toMatchObject({ "cross-origin-opener-policy": "same-origin", "x-content-type-options": "nosniff" });
  expect(response.headers()["content-security-policy"]).not.toMatch(/unsafe-|\*|https?:/);
  // `open` waited for the page. A locator that waits may never end here: `arrive` of `support.mjs` says why.
  expect(await page.getByRole("heading", { level: 1 }).allTextContents()).toEqual([say("home.works")]);
});

test("adm_2_7 a notice that was refused can be brought back", async ({ page, open }) => {
  const server = await open("console-attention");
  const [notice] = example("getInstallation").notices.concat(server.answers.get("getInstallation").notices);
  server.answer("answerNotice", () => void server.change("getInstallation", (home) => (home.notices = [])));
  server.answer("reopenNotice", () => void server.change("getInstallation", (home) => (home.notices = [notice])));
  await button(page, "notices.not-wanted-passkey").click();
  await expect(page.getByText(say("notices.not-wanted-done"))).toBeVisible();
  await expect(page.getByRole("heading", { name: say("notices.second-passkey-title") })).toHaveCount(0);
  expect(server.requests("answerNotice")[0].body).toEqual({ answer: "not_wanted" });
  await button(page, "app.undo").click();
  await expect(page.getByRole("heading", { name: say("notices.second-passkey-title") })).toBeVisible();
});

test("adm_2_8 a service is started again, and no other", async ({ page, open }) => {
  const server = await open("services-down");
  await button(page, "console.service.start-again").click();
  await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
  expect(server.requests("startService").map(({ path }) => path)).toEqual([{ service: "ceyx" }]);
});

test("adm_2_2 the record loads more, and an altered one is reviewed", async ({ page, open }) => {
  const older = { ...example("getRecord"), more: false, entries: [{ entry: 407, at: "2026-12-20T09:12:00-04:00", action: "restore", actor: "rescue", name: null, target: {} }] };
  const server = await start(open, "/record", (one) => {
    one.answer("getRecord", ({ query }) => (query.before ? older : { ...example("getRecord"), altered: 57 }));
  });
  await button(page, "record.more").click();
  await expect(page.getByText(say("console.record.restore"))).toBeVisible();
  await expect(button(page, "record.more")).toHaveCount(0);
  expect(server.requests("getRecord").at(-1).query).toEqual({ before: "408" });
  await button(page, "console.record.review").click();
  await page.getByRole("dialog").getByRole("button", { name: say("console.record.review") }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(server.requests("reviewRecord").map(({ body }) => body)).toEqual([{ head: example("getRecord").head }]);
});

test("adm_6_6 case_7i a record that changed is read again before it is marked", async ({ page, open }) => {
  const server = await open("record-altered");
  server.refuse("reviewRecord", "Busy", (problem) => {
    Object.assign(problem, { code: "ORN_ADM_ORDER_REFUSED", text: null });
    delete problem.task;
  });
  const before = server.requests("getRecord").length;
  await button(page, "console.record.review").click();
  await page.getByRole("dialog").getByRole("button", { name: say("console.record.review") }).click();
  await expect(page.locator(".trouble")).toContainText("ORN_ADM_ORDER_REFUSED");
  await expect.poll(() => server.requests("getRecord").length).toBe(before + 1);
});

test("adm_6_6 older entries that could not be loaded are told beside their button", async ({ page, open }) => {
  const server = await open("record");
  server.refuse("getRecord", "Failed");
  await button(page, "record.more").click();
  await expect(page.getByText(say("console.record.more-failed"))).toBeVisible();
  await expect(button(page, "record.more")).toBeVisible();
});

test("exp_4_1 a page that fails while it is drawn says so, and can be opened again", async ({ page, open }) => {
  await open("console-a");
  await page.evaluate(() => {
    globalThis.whole = Array.prototype.slice;
    // eslint-disable-next-line no-extend-native
    Array.prototype.slice = function (...given) {
      if (this[0]?.good !== undefined) throw new Error("nobody foresaw it");
      return globalThis.whole.apply(this, given);
    };
  });
  await link(page, "backups.title").first().click();
  await expect(page.locator(".message.negative")).toContainText(say("console.error.unknown.happened").replace(/\.$/, ""));
  await expect(page.locator(".top .account")).toBeVisible();
  await page.evaluate(() => (Array.prototype.slice = globalThis.whole));
  await button(page, "app.retry").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("backups.title"));
});

test("adm_2_1 case_23 while the state is not known nothing says that everything works", async ({ page, open }) => {
  const server = await open("console-a");
  await page.clock.install();
  await cutFrom(page, server);
  await link(page, "record.title").click();
  await page.goBack();
  // The connection is back only once the page said that it could not read.
  await expect(button(page, "app.retry")).toBeVisible();
  await expect(page.getByText(say("home.works"))).toHaveCount(0);
  server.restore();
  await page.clock.runFor(5_000);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("home.works"));
  await cutFrom(page, server);
  await page.clock.runFor(31_000);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("console.home.unknown"));
  await expect(page.getByText(say("home.works"))).toHaveCount(0);
});

for (const [theme, media] of [...Object.entries(THEMES), ["forced colors", { forcedColors: "active" }]]) {
  test(`exp_2_2 adm_2_1 the shape of the first screen says nothing in ${theme}`, async ({ page, open }) => {
    await page.emulateMedia(media);
    await open("loading");
    expect((await page.locator(".waiting").innerText()).trim()).toBe("");
    expect(await page.locator(".waiting .seal svg").count()).toBe(0);
  });
}

test("exp_5_2 the focus never falls to nowhere when what had it goes away", async ({ page, open }) => {
  const title = page.getByRole("heading", { level: 1 });
  const server = await open("console-attention");
  server.answer("answerNotice", () => void server.change("getInstallation", (home) => (home.notices = [])));
  await button(page, "notices.not-wanted-passkey").press("Enter");
  await expect(title).toBeFocused();
  await button(page, "app.undo").press("Enter");
  await expect(title).toBeFocused();
  await button(page, "backups.now").press("Enter");
  await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
  await expect(title).toHaveText(say("progress.title.backup"));
  await expect(title).toBeFocused();
  server.refuse("getBackups", "SignInRequired", (problem) => (problem.session = "ended"));
  await page.getByRole("main").locator(".buttons a").press("Enter");
  await expect(title).toHaveText(say("ended.title"));
  await expect(title).toBeFocused();
});

test("exp_5_1 with motion a page opens with its title, and nothing breaks", async ({ page, open }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await open("console-a");
  await link(page, "services.title").click();
  await expect(page.getByRole("heading", { level: 1, name: say("services.title") })).toBeFocused();
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("home.works"));
});

test("eng_1_5 the licences of what the console brings go with it", async ({ page, open }) => {
  await start(open, "/", () => undefined, PRODUCT);
  const text = read("dist/licences.txt");
  for (const name of ["svelte ", "lucide ", "@fontsource/inter "]) expect(text).toContain(name);
  expect(text).toContain("SIL OPEN FONT LICENSE");
});

test("adm_2_4 the report is seen whole before it is saved, and goes nowhere", async ({ page, open }) => {
  const server = await open("diagnostic");
  const { report, name } = example("getDiagnosticReport");
  await expect(page.getByRole("region", { name: say("report.content") })).toHaveText(report);
  const before = server.received.length;
  const [download] = await Promise.all([page.waitForEvent("download"), button(page, "report.save").click()]);
  expect(download.suggestedFilename()).toBe(name);
  expect(server.received).toHaveLength(before);
});

test("adm_1_1 case_24 who only reads the record enters in it, and nothing leads to another page", async ({ page, open }) => {
  const server = await start(open, "/", (one) => one.change("getSession", (session) => (session.roles = ["auditor"])));
  await expect(page).toHaveURL(/\/record$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("record.title"));
  expect(await page.locator("a").count()).toBe(0);
  expect(new Set(server.received.map(({ name }) => name))).toEqual(new Set(["getSession", "getRecord"]));
});

test("adm_1_1 a person whose role ended is told so, and the page asks no more", async ({ page, open }) => {
  const server = await open("console-a");
  server.change("getSession", (session) => (session.roles = ["reader"]));
  const before = server.received.length;
  await link(page, "services.title").click();
  await expect(page.getByRole("heading", { level: 1, name: say("refused.title") })).toBeFocused();
  expect(server.received.slice(before).map(({ name }) => name)).toEqual(["getServices", "getSession"]);
});

test("adm_1_1 the page of who is not an administrator asks for nothing of the installation", async ({ page, open }) => {
  const server = await open("not-administrator");
  await expect(page.getByRole("heading", { name: say("refused.title") })).toBeVisible();
  expect(server.received.map(({ name }) => name)).toEqual(["getSession"]);
});

test("adm_1_4 a session that ends while the page is open says why, and signs in again", async ({ page, open }) => {
  const server = await open("console-a");
  server.refuse("getRecord", "SignInRequired", (problem) => (problem.session = "ended"));
  await link(page, "record.title").click();
  await expect(page.getByText(say("console.session.ended-hours"))).toBeVisible();
  await button(page, "ended.again").click();
  await expect(page).toHaveURL(/\/sign-in$/);
});

test("adm_2_6 the account: the language of the person, and the way out", async ({ page, open }) => {
  const server = await open("console-a");
  await page.getByRole("button", { name: say("account.open", { initials: "MR", name: "Mariana Rojas" }) }).click();
  await page.getByRole("radio", { name: "English" }).check({ force: true });
  await expect(page.getByRole("heading", { level: 1, includeHidden: true })).toHaveText(say("home.works", {}, "en"));
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  expect(server.requests("setLanguage")[0].body).toEqual({ language: "en" });
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/sign-out$/);
  expect(server.requests("signOut")).toHaveLength(1);
});

test("adm_2_6 without a connection the page is covered at once, and the session is closed when it is back", async ({ page, open }) => {
  const server = await open("console-a");
  await page.clock.install();
  await page.locator(".top .account").click();
  await cutFrom(page, server);
  await button(page, "console.account.sign-out").click();
  await expect(page.getByRole("heading", { level: 1, name: say("console.account.sign-out") })).toBeFocused();
  await expect(page.getByText(say("home.works"))).toHaveCount(0);
  server.restore();
  // The page waits 5 seconds between two attempts.
  await expect.poll(async () => {
    if (!page.url().endsWith("/sign-out")) await page.clock.runFor(5_000).catch(() => undefined);
    return page.url();
  }).toMatch(/\/sign-out$/);
});

test("exp_4_4 a language chosen without a connection says so in the same place", async ({ page, open }) => {
  const server = await open("account-dialog");
  await cutFrom(page, server);
  await page.getByRole("radio", { name: "English" }).check({ force: true });
  await expect(page.getByRole("dialog").getByText(say("lost.title", {}, "en"))).toBeVisible();
});

test("adm_2_6 signed out, the back button of the browser asks to sign in", async ({ page, open }) => {
  const server = await open("backups");
  await page.getByRole("button", { name: say("account.open", { initials: "MR", name: "Mariana Rojas" }) }).click();
  await button(page, "console.account.sign-out").click();
  await expect(page).toHaveURL(/\/sign-out$/);
  server.refuse("getSession", "SignInRequired", (problem) => (problem.session = "absent"));
  await page.goBack();
  await expect(page.getByRole("heading", { name: say("ended.title") })).toBeVisible();
  await expect(page.getByText(say("backups.kept"))).toHaveCount(0);
});

test("exp_1_4 every question has a way back, an answer already chosen, and the count of its steps", async ({ page, open }) => {
  for (const [name, key] of [["open-to-devices", "address.allow"], ["other-tasks", "other.uninstall"]]) {
    await open(name);
    await button(page, key).or(page.getByRole("button").filter({ hasText: say(key) })).first().click();
    await expect(page.getByRole("dialog").getByRole("button", { name: say("app.cancel") })).toBeVisible();
  }
  await open("task");
  await expect(page.getByText(say("progress.step", { step: 3, all: 5 })).filter({ visible: true }).first()).toBeVisible();
  await page.getByRole("button", { name: say("account.open", { initials: "MR", name: "Mariana Rojas" }) }).click();
  await expect(page.getByRole("radio", { name: "Español" })).toBeChecked();
});

test("adm_2_5 in the product, every link leads to a page that exists, and an unknown address has its way back", async ({ page, open }) => {
  const server = await start(open, "/", (one) => one.change("getInstallation", (home) => (home.backups.failure = { nights: 3, cause: "space" })), PRODUCT);
  const seen = new Set(["/"]);
  const waiting = ["/"];
  while (waiting.length > 0) {
    await page.goto(server.address + waiting.shift());
    await ready(page);
    await expect(page.getByRole("heading", { name: say("console.missing-page.title") })).toHaveCount(0);
    for (const path of await page.locator("a[href^='/']").evaluateAll((links) => links.map((one) => one.pathname))) {
      if (!seen.has(path)) waiting.push(path);
      seen.add(path);
    }
  }
  const people = example("getPeople");
  const persons = [...people.people, ...people.invitations].map(({ person }) => `/people/${person}`);
  // The devices are already allowed, and the account has the way to its passkeys.
  expect([...seen].sort()).toEqual([
    "/", "/address", "/address/guide", "/address/names", "/address/names/computer", "/address/names/router", "/backups", "/backups/check-code", "/backups/seals", "/backups/settings", "/keys", "/keys/recovery", "/other-tasks",
    "/other-tasks/report", "/pause", "/people", "/people/invite", "/record", "/restore", "/services", "/versions", ...persons,
  ].sort());
  await page.goto(`${server.address}/nowhere`);
  await link(page, "console.missing-page.go").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("console.home.attention"));
});

const PRESSED = [
  "/", "/address", "/address/devices", "/address/guide", "/address/names", "/address/names/computer", "/address/names/router", "/backups", "/backups/settings", "/backups/seals", "/backups/check-code", "/other-tasks", "/other-tasks/report",
  "/record", "/restore", "/services", "/versions", "/keys", "/keys/recovery", "/pause", "/people", "/people/invite", `/people/${LUCIA}`, `/people/${ELENA}`,
  `/people/${ELENA}/invitation`, "/account/passkey", "/nowhere",
];
for (const path of PRESSED) {
  test(`adm_2_5 in the product, every button of ${path.replace(LUCIA, "a person").replace(ELENA, "who was invited")} does something that a person can see`, async ({ page, open, context }) => {
    await context.grantPermissions(["clipboard-write"]).catch(() => undefined);
    // The dialog of the browser to print, and its other tabs, are out of the page.
    await page.addInitScript(() => (globalThis.print = () => (globalThis.outside = "printed")));
    context.on("page", (other) => void other.close().catch(() => undefined));
    const prepare = (one) => {
      one.change("getInstallation", (home) => home.notices.push({ notice: "1".repeat(32), text: "notice.no-device", parameters: {}, severity: "attention", place: "devices", count: 1, refusable: false, reviewable: false }));
    };
    const server = await start(open, path, prepare, PRODUCT);
    const state = async () => JSON.stringify([page.url(), await page.locator("#console").innerText(), await page.evaluate(() => globalThis.outside), await page.locator("dialog[open], video").count(), server.received.filter(({ headers }) => !headers["ornis-background"]).length]);
    // One that waits for a change says so, and does nothing.
    const buttons = page.locator("button:visible:not([aria-disabled=true])");
    const count = await buttons.count();
    expect(count).toBeGreaterThan(0);
    for (let index = 0; index < count; index += 1) {
      await page.goto(server.address + path);
      await ready(page);
      const before = await state();
      const name = await buttons.nth(index).innerText();
      await buttons.nth(index).click();
      await expect.poll(state, { message: `${path}: ${name}` }).not.toBe(before);
    }
  });
}

/** The section with everything that a task needs to be reached. */
const everything = (one) => {
  one.change("getAddress", (address) => (address.devices = "others")).change("getRecord", (record) => (record.altered = 57));
  one.change("getInstallation", (home) => (home.services[0].state = "down"));
  one.change("getServices", ({ services }) => Object.assign(services[0], { state: "down", since: "2026-12-23T10:12:00-04:00" }));
};

/**
 * Each task: the clicks that reach it, by their text, and what shows that it is reached. The answer to a
 * question is part of the task, and not of the way to it.
 */
const TASKS = {
  "make a backup": [["backups.now"], ({ page, main }) => expect(page).toHaveURL(/\/tasks\//)],
  "see the backups": [["backups.title"], ({ page, main }) => expect(main).toContainText(say("backups.kept"))],
  "see the state of the services": [["services.title"], ({ page, main }) => expect(main).toContainText(say("services.ceyx"))],
  "start a service": [["services.title", "console.service.start-again"], ({ page, main }) => expect(page).toHaveURL(/\/tasks\//)],
  "copy the address": [["address.title", "address.copy"], ({ page, main }) => expect(main.or(page.locator(".toast"))).toContainText([/./])],
  "read the record": [["record.title"], ({ page, main }) => expect(page.locator(".entries").first()).toBeVisible()],
  "mark the record as reviewed": [["record.title", "console.record.review"], ({ page, main }) => expect(page.getByRole("dialog")).toBeVisible()],
  "see the versions": [["versions.title"], ({ page, main }) => expect(main).toContainText(say("versions.how"))],
  "save the diagnostic report": [["other.title", "other.report", "report.save"], ({ page, main }) => expect(main).toContainText(say("report.saved"))],
  "guide a device": [["address.title", "address.add"], ({ page, main }) => expect(main).toContainText(say("guide.compare"))],
  "help a computer that does not find Ornis": [["address.title", "names.title", "names.a-computer"], ({ page, main }) => expect(main).toContainText(say("names.line"))],
  "help a phone that does not find Ornis": [["address.title", "names.title", "names.a-phone"], ({ page, main }) => expect(main).toContainText(say("names.all"))],
  "change the folder or the number of backups": [["backups.title", "backups.folder"], ({ page, main }) => expect(main).toContainText(say("keep.title"))],
  "see the check code": [["backups.title", "backups.folder", "keep.code"], ({ page, main }) => expect(page.locator(".paper")).toBeVisible()],
  "change the outside copy of the seals": [["backups.title", "backups.seals"], ({ page, main }) => expect(main).toContainText(say("seals.where"))],
  "restore a backup": [["backups.title", "backups.restore"], ({ page, main }) => expect(main).toContainText(say("restore.file"))],
  "see the people": [["people.title"], ({ page, main }) => expect(main).toContainText(say("people.roles"))],
  "invite a person": [["home.invite"], ({ page, main }) => expect(main).toContainText(say("invite.may"))],
  "cancel or repeat an invitation": [["people.title", "Elena Paz"], ({ page, main }) => expect(main).toContainText(say("pending.again"))],
  "change a role, remove a passkey or a person": [["people.title", "Lucía Fernández"], ({ page, main }) => expect(main).toContainText(say("people.lost"))],
  "rotate the keys": [["other.title", "other.keys"], ({ page, main }) => expect(main).toContainText(say("keys.go"))],
  "rotate the recovery key": [["other.title", "other.keys", "keys.recovery"], ({ page, main }) => expect(main).toContainText(say("recovery-key.in-use"))],
  "pause Ornis": [["other.title", "other.pause", "pause.go"], ({ page, main }) => expect(page).toHaveURL(/\/$/)],
  uninstall: [["other.title", "other.uninstall"], ({ page, main }) => expect(page.getByRole("dialog")).toBeVisible()],
};

for (const [task, [clicks, reached]] of Object.entries(TASKS)) {
  test(`exp_1_1 exp_1_2 to ${task} is at most 3 clicks from the first screen`, async ({ page, open }) => {
    expect(clicks.length).toBeLessThanOrEqual(3);
    const server = await start(open, "/", everything, PRODUCT);
    const main = page.getByRole("main");
    for (const name of clicks) await main.locator("a, button").filter({ hasText: say(name) ?? name }).last().click();
    await reached({ page, main });
    if (clicks[0] === "backups.now") expect(server.requests("startBackup")).toHaveLength(1);
    if (clicks.includes("console.service.start-again")) expect(server.requests("startService")).toHaveLength(1);
  });
}

test("exp_1_1 the language, signing out and the own passkeys are 2 clicks from the first screen", async ({ page, open }) => {
  await start(open, "/", everything, PRODUCT);
  await page.locator(".top .account").click();
  for (const [role, name] of [["radio", "English"], ["button", say("console.account.sign-out")], ["link", say("passkey.own")]]) {
    await expect(page.getByRole(role, { name })).toBeVisible();
  }
});

test("exp_1_1 while only this computer opens Ornis, the others are allowed in 3 clicks", async ({ page, open }) => {
  await start(open, "/", onlyHere, PRODUCT);
  for (const name of ["address.title", "address.allow", "address.allow"]) await page.getByRole("main").locator("a, button").filter({ hasText: say(name) }).last().click();
  await expect(page.getByRole("dialog")).toBeVisible();
});

for (const name of ["console-a", "console-attention", "console-severe", "home-unknown", "home-attention", "order-not-arrived", "toast", "loading"]) {
  test(`exp_5_1 on a phone the title of ${name} is no larger than that of any page`, async ({ page, open }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await open(name);
    // WebKit says 33.600002px: a hundredth of a pixel is nothing that a person sees.
    const measured = () => page.evaluate(() => {
      const title = getComputedStyle(document.querySelector(".home h1"));
      const size = (selector) => [...document.querySelectorAll(selector)].map((one) => getComputedStyle(one)).map(({ width, height }) => `${width} ${height}`);
      return { title: [title.fontSize, title.fontWeight, `${Math.round(parseFloat(title.lineHeight) * 100) / 100}px`], seal: size(".home .seal"), icon: size(".home .seal svg") };
    });
    const icon = (side) => (name === "loading" ? [] : [side]);
    for (const width of [390, 320, 639]) {
      await page.setViewportSize({ width, height: 844 });
      expect(await measured(), `${width}`).toEqual({ title: ["28px", "700", "33.6px"], seal: ["48px 48px"], icon: icon("24px 24px") });
    }
    await page.setViewportSize({ width: 640, height: 844 });
    expect(await measured()).toMatchObject({ seal: ["72px 72px"], icon: icon("32px 32px") });
    expect(parseFloat((await measured()).title[0])).toBeGreaterThan(28);
  });
}

test("exp_5_1 a printed page is light and has no buttons", async ({ page, open }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await open("record");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.emulateMedia({ colorScheme: "dark", media: "print" });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
  await expect(page.locator(".back")).toBeHidden();
});

test("exp_5_3 the console asks for no password, and holds no field to type one", async ({ page, open }) => {
  for (const name of ["session-ended", "open-to-devices", "other-tasks"]) {
    await open(name);
    expect(await page.locator("input, textarea").count(), name).toBe(0);
  }
});

test("exp_6_2 the page of the versions asks only ornis, and its link opens apart", async ({ page, open }) => {
  await open("versions");
  const download = link(page, "versions.download");
  await expect(download).toHaveAttribute("rel", "noopener noreferrer");
  await expect(download).toHaveAttribute("target", "_blank");
});

test("adm_2_1 the back button of the browser goes back, and the address is that of the page", async ({ page, open }) => {
  await open("console-a");
  await link(page, "services.title").click();
  await expect(page).toHaveURL(/\/services$/);
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("home.works"));
});
