// Hostile data in every field, and nothing kept in the browser (ENG-1.15, PRI-6).
import { expect, InventedServer, overflowing, ready, test } from "./support.mjs";
import { example } from "../server/invented.mjs";
import { STORIES, taskAt } from "../server/story.mjs";
import { ELENA, LUCIA } from "../server/story-tasks.mjs";

const MARKUP = '"><img src=x onerror=alert(1)><script>alert(2)</script><svg onload=alert(3)>';
const HOSTILE = { markup: MARKUP, long: "W".repeat(10_000), "right to left": `\u202e\u2067${"\u05d0\u05d1 ".repeat(30)}`, controls: "\u0000\u0007\u001b[2J\u200b\u2028\r\n\t" };
/** The members whose form the document fixes: anything else there is not an answer of the document. */
const FIXED = new Set(["now", "checked", "last", "next", "since", "until", "renews", "at", "installed", "started", "ended", "expected_end", "last_backup", "state", "kind", "severity", "text", "task", "notice", "service", "step", "code", "address", "fingerprint", "download", "dashboards", "token", "language", "roles", "actor", "action", "cause", "certificate", "devices", "internet", "place", "identifier", "head", "person", "passkey", "role", "device", "expires", "last_used", "since", "file", "choice", "system", "guide", "names", "root", "last_arrival"]);
const READS = { "/": "getInstallation", "/services": "getServices", "/backups": "getBackups", "/address": "getAddress", "/record": "getRecord", "/versions": "getVersions", "/other-tasks/report": "getDiagnosticReport",
  "/people": "getPeople", "/people/{lucia}": "getPeople", "/people/{elena}": "getPeople", "/account/passkey": "getOwnPasskeys", "/address/guide": "getAddress",
  "/address/names": "getNames", "/address/names/computer": "getNames", "/address/names/router": "getNames",
  "/backups/settings": "getBackupSettings", "/backups/seals": "getSeals", "/restore": "getRestoreFiles", "/keys": "getKeys", "/keys/recovery": "getKeys", "/pause": "getInstallation" };
const PERSONS = { "{lucia}": LUCIA, "{elena}": ELENA };
const addressOf = (path) => path.replace(/\{\w+\}/, (name) => PERSONS[name]);

/** Writes a text in every free field of an answer. */
function poison(value, text) {
  if (Array.isArray(value)) return value.map((one) => (typeof one === "string" ? text : poison(one, text)));
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, member]) => {
      const inFolder = key === "place" && Object.hasOwn(value, "label");
      if (Array.isArray(member) && FIXED.has(key)) return [key, member];
      if (typeof member === "string" && (!FIXED.has(key) || inFolder) && !/^ornis-report/.test(member)) return [key, text];
      return [key, typeof member === "object" ? poison(member, text) : member];
    }),
  );
}

for (const [kind, text] of Object.entries(HOSTILE)) {
  test(`eng_1_15 ${kind} in every field breaks no screen and runs nothing`, async ({ page, open }) => {
    await page.setViewportSize({ width: 320, height: 800 });
    for (const [path, name] of Object.entries(READS)) {
      const server = await new InventedServer().start();
      server.answer("getSession", poison(example("getSession"), text));
      const story = { "/": "console-severe", "/services": "services-down" }[path];
      if (story) STORIES[story][1](server);
      const body = poison(server.answers.get(name) ?? example(name), text);
      if (name === "getAddress") body.root.code = example("getAddress").root.code;
      if (name === "getInstallation") body.task = poison(taskAt("backup", 2), text);
      server.answer(name, body);
      await open({ server, path: addressOf(path) });
      expect(await page.locator("#console :is(img, script, iframe, object, embed):not(.logo img)").count(), path).toBe(0);
      expect(await overflowing(page), path).toEqual([]);
    }
  });
}

test("eng_1_15 an answer that is not of the document never reaches a screen", async ({ page, open }) => {
  for (const raw of [null, [], { clock: 1 }, { ...example("getVersions"), download: "javascript:alert(1)" }]) {
    const server = await new InventedServer().start();
    server.answer("getVersions", { raw: raw ?? "null" });
    await open({ server, path: "/versions" });
    await expect(page.locator(".message.negative")).toBeVisible();
    expect(await page.locator("a[href^='javascript']").count()).toBe(0);
  }
});

test("eng_1_15 no token, value or secret stays in the storage of the browser or in an address", async ({ page, open, context }) => {
  const seen = [];
  page.on("request", (request) => seen.push(request.url()));
  const server = await open("console-a");
  for (const path of Object.keys(READS)) {
    await page.goto(server.address + addressOf(path));
    await ready(page);
    const kept = await page.evaluate(async () => [localStorage.length, sessionStorage.length, (await indexedDB.databases?.())?.length ?? 0, document.cookie, JSON.stringify(history.state)]);
    expect(kept, path).toEqual([0, 0, 0, "", "null"]);
  }
  expect((await context.storageState()).cookies).toEqual([]);
  const { token, name, organization } = example("getSession");
  for (const secret of [token, name, organization]) expect(seen.join("\n")).not.toContain(encodeURIComponent(secret));
});

test.describe("the policy", () => {
  test.use({ refusals: true });
  test("eng_1_15 it refuses a script and a text as markup", async ({ page, open }) => {
  await open("console-a");
  const refused = await page.evaluate(() => {
    const script = document.createElement("script");
    script.append("globalThis.ran = true");
    document.head.append(script);
    let typed = "trustedTypes" in globalThis ? "allowed" : "refused";
    try {
      document.createElement("p").innerHTML = "<b>1</b>";
    } catch {
      typed = "refused";
    }
    return [globalThis.ran === true, typed];
  });
  expect(refused).toEqual([false, "refused"]);
  });
});
