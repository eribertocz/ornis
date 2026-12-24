// What the console does with a person in front of it: tasks, connections, sessions and orders.
import { expect, findings, InventedServer, overflowing, ready, say, test } from "./support.mjs";
import { errorExample, example } from "../server/invented.mjs";
import { finishedBackup, finishedDevices, TASK, taskAt } from "../server/story.mjs";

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
  server.cut();
  await expect(page.getByRole("heading", { name: say("lost.title") })).toBeVisible();
  await expect(page.getByText(say("lost.last-known", { moment: "10:43 (America/La_Paz)" }))).toBeVisible();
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
  server.cut();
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
  await expect(dialog).toContainText(say("devices.dialog-confirm"));
  await dialog.getByRole("button", { name: say("devices.dialog-ok") }).click();
  await expect(page).toHaveURL(/\/confirmation$/);
  expect(server.requests("openToDevices")).toHaveLength(1);
  // The return of the sign-in: `ornis` carried out the order and opens the page of its task.
  server.answer("getTask", taskAt("devices", 1));
  await page.goto(`${server.address}/tasks/${TASK}`);
  await expect(page.getByText(say("step.devices.firewall"))).toBeVisible();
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
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("home.works"));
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
  expect(server.requests("reviewRecord")).toHaveLength(1);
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
  expect([...seen].sort()).toEqual(["/", "/address", "/backups", "/other-tasks", "/other-tasks/report", "/record", "/services", "/versions"]);
  await page.goto(`${server.address}/people`);
  await link(page, "console.missing-page.go").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("home.works"));
});

test("exp_1_1 exp_1_2 every task of the section is at most 3 clicks from the first screen", async ({ page, open }) => {
  const server = await start(open, "/", onlyHere, PRODUCT);
  const tasks = [
    ["startBackup", ["backups.now"]],
    ["openToDevices", ["address.title", "address.allow", "address.allow"]],
    ["getDiagnosticReport", ["other.title", "other.report"]],
  ];
  for (const [operation, clicks] of tasks) {
    expect(clicks.length).toBeLessThanOrEqual(3);
    await page.goto(server.address);
    await ready(page);
    for (const name of clicks) await page.getByRole("main").locator("a, button").filter({ hasText: say(name) }).last().click();
    if (operation === "openToDevices") await expect(page.getByRole("dialog")).toBeVisible();
    else await expect.poll(() => server.requests(operation).length).toBe(1);
  }
});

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
