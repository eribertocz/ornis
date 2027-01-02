// The assistant for a device that does not find Ornis (NET-2.6), with a person in front of it.
import { expect, InventedServer, say, test } from "./support.mjs";
import { example } from "../server/invented.mjs";
import { finishedDevices, TASK } from "../server/story.mjs";
import { arrives } from "../server/story-tasks.mjs";

const SOON = { timeout: 10_000 };
const title = (page) => page.getByRole("heading", { level: 1 });
const link = (page, key) => page.getByRole("link", { name: say(key) });
const shown = (server) => server.requests("showNames").map(({ body }) => body);

async function start(open, path, prepare = () => undefined) {
  const server = await new InventedServer().start();
  prepare(server);
  await open({ server, path });
  return server;
}

test("net_2_6 each system has its line to copy, and only the pages of steps say which address they showed", async ({ page, open, context, browserName }) => {
  const server = await start(open, "/address/names");
  await expect(title(page)).toHaveText(say("names.title"));
  await expect(page.getByText(say("names.open"))).toBeVisible();
  expect(shown(server)).toEqual([]);
  await link(page, "names.a-computer").click();
  const { lines } = example("getNames");
  const line = page.locator(".command");
  await expect(line).toHaveText(lines.windows);
  await expect.poll(() => shown(server)).toEqual([{ address: "192.168.1.20" }]);
  for (const [name, text] of [["macOS", lines.unix], ["Linux", lines.unix], ["Windows", lines.windows]]) {
    await page.getByRole("radio", { name }).check();
    await expect(line).toHaveText(text);
    await expect(page.getByText(say(`names.terminal.${name.toLowerCase()}-how`))).toBeVisible();
  }
  if (browserName === "chromium") {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.getByRole("button", { name: say("names.line-copy") }).click();
    await expect(page.getByRole("button", { name: say("address.copied") })).toBeVisible();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(lines.windows);
  }
  // The page reads again, and the same address is not said twice.
  await expect.poll(() => server.requests("getNames").length, SOON).toBeGreaterThan(2);
  expect(shown(server)).toHaveLength(1);
});

test("net_2_6 case 2o the page of steps shows the new address and says it once more", async ({ page, open }) => {
  const server = await start(open, "/address/names/router");
  await expect(page.getByText("192.168.1.20").first()).toBeVisible();
  server.change("getNames", (names) => (names.address = "192.168.1.77"));
  await expect(page.getByText("192.168.1.77").first()).toBeVisible(SOON);
  await expect.poll(() => shown(server), SOON).toEqual([{ address: "192.168.1.20" }, { address: "192.168.1.77" }]);
});

test("net_2_6 adm_1_4 an address that was not kept is said again with the next answer, and only a few times", async ({ page, open }) => {
  await page.clock.install();
  const server = await start(open, "/address/names/router", (one) => one.refuse("showNames", "Failed"));
  await expect.poll(() => shown(server).length).toBe(1);
  // The page counts each second, and it reads each five.
  await page.clock.runFor(4000);
  expect(shown(server)).toHaveLength(1);
  for (let read = 0; read < 12; read += 1) {
    const before = server.requests("getNames").length;
    await page.clock.runFor(5000);
    await expect.poll(() => server.requests("getNames").length).toBeGreaterThan(before);
  }
  expect(shown(server)).toHaveLength(3);
  // The person is not told of it: the steps are right.
  await expect(page.getByText(say("names.router.add"), { exact: true })).toBeVisible();
  await expect(page.locator(".trouble")).toHaveCount(0);
});

test("net_2_6 case 2n a device that arrives is told in every page, and leads to the certificate", async ({ page, open }) => {
  for (const path of ["/address/names", "/address/names/computer", "/address/names/router"]) {
    // One that arrived before the page opened is not the one that is awaited.
    const server = await start(open, path, (one) => one.change("getNames", (names) => (names.last_arrival = "2026-12-23T09:00:00-04:00")));
    await expect(page.getByText(say("devices.waiting"))).toBeVisible();
    arrives(server);
    await expect(page.getByText(say("devices.arrived"))).toBeVisible(SOON);
    await expect(link(page, "names.has-it")).toHaveAttribute("href", "/address");
    await link(page, "devices.install").click();
    await expect(title(page)).toHaveText(say("guide.title"));
  }
});

test("net_2_6 case 2n a device that arrives while the person goes from one page to another is not lost", async ({ page, open }) => {
  const server = await start(open, "/address/names");
  await expect(page.getByText(say("devices.waiting"))).toBeVisible();
  arrives(server);
  // By the clock of `ornis` the next page opens after it.
  server.change("getNames", (names) => (names.clock.now = names.clock.now.replace("T10:43", "T10:45")));
  await link(page, "names.a-phone").click();
  await expect(page.getByText(say("devices.arrived"))).toBeVisible(SOON);
  // Who leaves and comes back waits for another one.
  await link(page, "names.has-it").click();
  await link(page, "names.title").click();
  await expect(page.getByText(say("devices.waiting"))).toBeVisible();
});

test("net_2_6 case 2n with an own domain the first device that does not arrive has no way to the assistant", async ({ page, open }) => {
  await page.clock.install();
  await start(open, "/address/devices", (one) => one.change("getAddress", (address) => Object.assign(address, { root: null, arrived: false })));
  await expect(page.getByText(say("devices.waiting"))).toBeVisible();
  await page.clock.runFor(125_000);
  await expect(page.getByText(say("devices.cause-apart"), { exact: true })).toBeVisible();
  await expect(page.getByText(say("devices.cause-name"), { exact: true })).toHaveCount(0);
  await expect(link(page, "devices.assistant")).toHaveCount(0);
});

test("net_2_6 case 2n without the local authority or other devices there is no way to the assistant, and its pages are absent", async ({ page, open }) => {
  const without = (one) => one.change("getAddress", (address) => (address.root = null)).refuse("getNames", "Absent");
  const server = await start(open, "/address", without);
  await expect(page.getByText(say("address.certificate"), { exact: true })).toBeVisible();
  await expect(link(page, "names.title")).toHaveCount(0);
  for (const path of ["/address/names", "/address/names/computer", "/address/names/router"]) {
    await page.goto(server.address + path);
    await expect(title(page)).toHaveText(say("console.missing-page.title"));
  }
  expect(shown(server)).toEqual([]);
});

test("net_2_6 ins_5_5 the failure of the first device leads to the assistant, whose back returns there", async ({ page, open }) => {
  await page.clock.install();
  const server = await start(open, `/tasks/${TASK}`, (one) => one.answer("getTask", finishedDevices()).change("getAddress", (address) => (address.arrived = false)));
  await expect(page.getByText(say("devices.waiting"))).toBeVisible();
  await expect(link(page, "devices.assistant")).toHaveCount(0);
  await page.clock.runFor(125_000);
  await expect(page.getByText(say("devices.cause-name"), { exact: true })).toBeVisible();
  await link(page, "devices.assistant").click();
  await expect(title(page)).toHaveText(say("names.title"));
  await link(page, "names.a-phone").click();
  await link(page, "names.back").click();
  await expect(title(page)).toHaveText(say("names.title"));
  await link(page, "devices.title").click();
  await expect(page).toHaveURL(`${server.address}/tasks/${TASK}`);
});

test("net_2_6 case 2o the notice of another address leads to the assistant", async ({ page, open }) => {
  const notice = { notice: "1".repeat(32), text: "notice.names-address-changed", parameters: { address: "192.168.1.77" }, severity: "attention", place: "names", count: 1, refusable: false, reviewable: false };
  await start(open, "/", (one) => one.change("getInstallation", (home) => home.notices.push(notice)));
  await expect(page.getByText(/192\.168\.1\.77/).first()).toBeVisible();
  await link(page, "names.title").click();
  await expect(page).toHaveURL(/\/address\/names$/);
});
