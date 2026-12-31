// The real server in real browsers: a person who signs in and works, and a page of another name of the same domain that attacks it
// (ADM-1.4). Nothing here is answered by a test: `network.mjs` only leads the browser to the console.
import { test as base, expect } from "@playwright/test";
import { readFromRepository } from "../../scripts/files.mjs";
import { operationsOf } from "../../scripts/generate/interface.mjs";
import { findings, isOfALostRequest, overflowing, say } from "../browser/support.mjs";
import { problems } from "../server/schema.mjs";
import { Network } from "./network.mjs";

const DOCUMENT = JSON.parse(readFromRepository("crates/ornis-console/openapi.json"));
const TASK = "7c1f4a90b2d84e6f9a035d1c8e72b640";
const ORDER = "0123456789abcdef0123456789abcdef";

const test = base.extend({
  network: async ({}, use) => {
    const network = await new Network().start();
    await use(network);
    network.stop();
  },
  context: async ({ browser, network }, use) => {
    const context = await browser.newContext({ ignoreHTTPSErrors: true, proxy: { server: network.address }, locale: "es-BO", reducedMotion: "reduce" });
    await use(context);
    await context.close();
  },
  page: async ({ context }, use) => {
    const page = await context.newPage();
    const complaints = [];
    page.on("pageerror", (error) => isOfALostRequest(error) || complaints.push(`error: ${error}`));
    page.on("dialog", (dialog) => (complaints.push(`dialog: ${dialog.message()}`), dialog.dismiss()));
    await use(page);
    expect(complaints).toEqual([]);
  },
});

const button = (page, key) => page.getByRole("button", { name: say(key), exact: true });
const title = (page) => page.getByRole("heading", { level: 1 });

/** Signs in as `person`, from the page that the console shows to whoever has no session. */
async function enter(page, network, person = "eva") {
  network.person = person;
  await page.goto(`${network.origin}/sign-in`);
  await expect(page).toHaveURL(`${network.origin}/`);
  await expect(title(page)).toBeVisible();
}

/**
 * A new page of somebody else on the same domain, for one attack that leaves it for the console: `Cross-Origin-Opener-Policy` makes
 * Firefox move such a page to another process, and what a test asks of it afterwards may never come (see `arrive`).
 */
async function attack(context, address, act, ...details) {
  const attacker = await context.newPage();
  await attacker.goto("https://other.acme.example/");
  const answered = context.waitForEvent("response", (response) => response.url() === address);
  await attacker.evaluate(act, [address, ...details]);
  const status = (await answered).status();
  await attacker.close();
  return status;
}

test("adm_1_4 adm_1_9 a person signs in, and the cookies are those of the console alone", async ({ page, context, network }) => {
  await enter(page, network);
  const cookies = (await context.cookies()).filter(({ domain }) => domain === network.console.host);
  expect(cookies.map(({ name, httpOnly, secure, sameSite, path }) => ({ name, httpOnly, secure, sameSite, path }))).toEqual([{ name: "__Host-ornis", httpOnly: true, secure: true, sameSite: "Strict", path: "/" }]);
  expect(await page.evaluate(() => document.cookie)).toBe("");
});

test("eng_1_15 the policy of the real server lets the console work and nothing else run", async ({ page, context, network }) => {
  const refused = [];
  page.on("console", (message) => message.type() === "error" && refused.push(message.text()));
  const asked = new Set();
  page.on("request", (request) => request.method() === "GET" && request.url().startsWith(network.origin) && asked.add(request.url()));
  await enter(page, network);
  expect(refused).toEqual([]);
  // The page, its files, its data and the sign-in. The server is asked again: WebKit does not tell a test the headers of every answer.
  expect(asked.size).toBeGreaterThan(4);
  for (const address of asked) {
    const response = await context.request.get(address, { maxRedirects: 0 });
    const policy = response.headers()["content-security-policy"];
    expect(policy, `${response.status()} ${address}`).toContain("require-trusted-types-for 'script'");
    expect(policy).not.toMatch(/unsafe-inline|unsafe-eval/);
  }
  const ran = await page.evaluate(async () => {
    // What the driver itself evaluates is not under the policy: what comes later is.
    await new Promise((resolve) => setTimeout(resolve, 0));
    const script = document.createElement("script");
    let typed = false;
    try {
      script.textContent = "globalThis.ran = true";
    } catch {
      typed = true;
    }
    document.body.append(script);
    const evaluated = (() => {
      try {
        return Function("return true")();
      } catch {
        return false;
      }
    })();
    const elsewhere = await fetch("https://other.acme.example/").then(() => true, () => false);
    return { ran: globalThis.ran === true, evaluated, elsewhere, typed: typed || !("trustedTypes" in globalThis) };
  });
  expect(ran).toEqual({ ran: false, evaluated: false, elsewhere: false, typed: true });
});

test("exp_2_2 the first screen is ready in less than one second", async ({ page, network }) => {
  await enter(page, network);
  const begun = Date.now();
  await page.goto(`${network.origin}/`, { waitUntil: "commit" });
  await expect(title(page)).toBeVisible();
  expect(Date.now() - begun).toBeLessThan(1000);
});

test("adm_1_4 a page of another name of the same domain changes nothing and reads nothing", async ({ page, context, network }) => {
  await enter(page, network);
  const before = await network.console.ask("record");
  const attacker = await context.newPage();
  await attacker.goto("https://other.acme.example/");
  const tried = await attacker.evaluate(async ([origin, order]) => {
    const outcome = (promise) => promise.then(async (response) => ({ type: response.type, text: response.type === "opaque" ? "" : await response.text() }), () => "refused");
    const json = { "content-type": "application/json" };
    const own = { "ornis-session": "A".repeat(43), "ornis-order": order };
    return {
      read: await outcome(fetch(`${origin}/api/1/session`, { credentials: "include" })),
      blind: await outcome(fetch(`${origin}/api/1/session`, { credentials: "include", mode: "no-cors" })),
      order: await outcome(fetch(`${origin}/api/1/backups`, { method: "POST", credentials: "include", mode: "no-cors" })),
      withHeaders: await outcome(fetch(`${origin}/api/1/backups`, { method: "POST", credentials: "include", headers: { ...own, ...json } })),
      signOut: await outcome(fetch(`${origin}/api/1/session`, { method: "DELETE", credentials: "include", headers: own })),
      beacon: navigator.sendBeacon(`${origin}/api/1/backups`, new Blob(["{}"], { type: "text/plain" })),
    };
  }, [network.origin, ORDER]);
  expect(tried).toMatchObject({ read: "refused", withHeaders: "refused", signOut: "refused" });
  for (const blind of [tried.blind, tried.order]) expect(blind === "refused" || blind.type === "opaque").toBe(true);

  // A frame of the console, to make somebody press its buttons: the browser shows nothing of it, so it never asks for its program.
  const loaded = [];
  // Only what the frame asks for: a browser may tell late of the beacon of before, which the page itself sent.
  attacker.on("request", (request) => request.url().startsWith(network.origin) && request.frame().parentFrame() !== null && loaded.push(new URL(request.url()).pathname));
  await attacker.evaluate((origin) => {
    const frame = document.createElement("iframe");
    frame.src = `${origin}/`;
    document.body.append(frame);
  }, network.origin);
  await attacker.waitForTimeout(500);
  expect(loaded).toEqual(["/"]);

  // A window of it, whose page the opener would read or lead elsewhere.
  const reached = await attacker.evaluate(async (origin) => {
    const other = open(`${origin}/`);
    await new Promise((resolve) => setTimeout(resolve, 800));
    try {
      return { closed: other.closed, text: other.document.body.textContent };
    } catch {
      return { closed: other.closed, text: null };
    }
  }, network.origin);
  expect(reached.text ?? "").toBe("");

  // A form that a press sends with the whole page.
  for (const [path, type] of [["/api/1/backups", "text/plain"], ["/api/1/record/review", "application/x-www-form-urlencoded"]]) {
    const press = ([action, enctype]) => {
      const form = Object.assign(document.createElement("form"), { method: "post", action, enctype });
      form.append(Object.assign(document.createElement("input"), { name: "language", value: "en" }));
      document.body.append(form);
      form.submit();
    };
    expect(await attack(context, network.origin + path, press, type), path).toBe(403);
  }
  expect(await network.console.ask("record")).toEqual(before);
  await page.reload();
  await expect(title(page)).toBeVisible();
  expect((await page.evaluate(() => fetch("/api/1/session").then((response) => response.json()))).name).toBe("eva");
});

test("adm_1_4 adm_2_6 a link of another page neither signs anybody out nor ends a sign-in in progress", async ({ page, context, network }) => {
  await enter(page, network);
  const press = ([address]) => {
    const link = Object.assign(document.createElement("a"), { href: address, textContent: "x" });
    document.body.append(link);
    link.click();
  };
  for (const [path, status] of [["/sign-out", 303], ["/signed-in?state=x&code=y", 400], ["/confirmation", 303]]) {
    expect(await attack(context, network.origin + path, press), path).toBe(status);
  }
  expect((await page.evaluate(() => fetch("/api/1/session").then((response) => response.status)))).toBe(200);
});

test("adm_1_9 case 15c a person who cancels reads one small page, in its language, and begins again", async ({ page, network }) => {
  network.person = null;
  const answered = page.waitForResponse((response) => response.url().includes("/signed-in?"));
  await page.goto(`${network.origin}/sign-in`);
  expect((await answered).status()).toBe(400);
  await expect(title(page)).toHaveText("Ornis no pudo completar el inicio de sesión");
  expect(await page.locator("script, img[src=x]").count()).toBe(0);
  expect(await page.locator(".brand img").evaluateAll((all) => all.filter((one) => one.checkVisibility() && one.naturalWidth > 0).length)).toBe(1);
  for (const width of [320, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    expect(await overflowing(page), `${width}`).toEqual([]);
    expect(await findings(page), `${width}`).toEqual([]);
  }
  await expect(page.getByRole("link")).toHaveCount(1);
  network.person = "eva";
  await page.getByRole("link", { name: "Entrar de nuevo" }).click();
  await expect(page).toHaveURL(`${network.origin}/`);
  await expect(title(page)).toBeVisible();
});

test("adm_1_1 a person without the role sees that this page is for administrators", async ({ page, network }) => {
  await enter(page, network, "lucia");
  await expect(title(page)).toHaveText(say("refused.title"));
});

test("adm_1_8 arc_3_3 a console opened again during a task shows its progress, and one that lost the connection says so and recovers", async ({ page, network }) => {
  await enter(page, network);
  await network.console.ask("task", { step: "remember" });
  await page.goto(`${network.origin}/tasks/${TASK}`);
  const step = (number) => page.getByText(say("progress.step", { step: number, all: 5 })).or(page.getByText(new RegExp(`^${say("progress.step", { step: number, all: 5 })}:`)));
  await expect(step(2).first()).toBeVisible();
  // The events of the server, without a new page.
  await network.console.ask("task", { step: "copy" });
  await expect(step(3).first()).toBeVisible();
  await page.reload();
  await expect(step(3).first()).toBeVisible();
  network.cut(true);
  await expect(page.getByText(say("lost.title"))).toBeVisible({ timeout: 15_000 });
  await network.console.ask("task", { step: "keep" });
  network.cut(false);
  await expect(page.getByText(say("lost.title"))).toHaveCount(0, { timeout: 15_000 });
  await expect(step(5).first()).toBeVisible();
});

test("adm_1_11 the language that a person chooses is that of its browser from then on", async ({ page, network }) => {
  await enter(page, network);
  const choose = () => page.evaluate(async (order) => {
    const { token } = await fetch("/api/1/session").then((response) => response.json());
    const headers = { "content-type": "application/json", "ornis-session": token, "ornis-order": order };
    return (await fetch("/api/1/session/language", { method: "PUT", headers, body: JSON.stringify({ language: "en" }) })).status;
  }, ORDER);
  expect(await choose()).toBe(204);
  await enter(page, network);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test("arc_3_2 every answer of the operations that reach their door is one of the document", async ({ page, network }) => {
  await enter(page, network);
  const ask = (method, path) => page.evaluate(async ([verb, address]) => {
    const { token } = await fetch("/api/1/session").then((response) => response.json());
    const headers = verb === "GET" ? {} : { "ornis-session": token, "ornis-order": [...crypto.getRandomValues(new Uint8Array(16))].map((byte) => byte.toString(16).padStart(2, "0")).join("") };
    const response = await fetch(address, { method: verb, headers });
    return { status: response.status, body: await response.json() };
  }, [method, path]);
  const isOf = (name, { status, body }) => {
    const [, , , operation] = operationsOf(DOCUMENT).find(([own]) => own === name);
    const { schema } = operation.responses[status].content["application/json"];
    expect(problems(DOCUMENT, schema, body), name).toEqual([]);
    return body;
  };
  for (const [name, path] of Object.entries({ getSession: "session", getInstallation: "installation", getServices: "services", getRecord: "record", getVersions: "versions", getDiagnosticReport: "diagnostic-report" })) {
    isOf(name, await ask("GET", `/api/1/${path}`));
  }
  await network.console.ask("down", { module: "ceyx" });
  for (const [name, path] of [["startBackup", "backups"], ["startService", "services/ceyx/start"]]) {
    const { task } = isOf(name, await ask("POST", `/api/1/${path}`));
    await expect.poll(async () => isOf("getTask", await ask("GET", `/api/1/tasks/${task}`)).state).toBe("finished");
  }
  isOf("getInstallation", await ask("GET", "/api/1/installation"));
  // One that no task of the installation answers yet says so with a problem of the document.
  const left = await ask("GET", "/api/1/people");
  expect([left.status, problems(DOCUMENT, { $ref: "#/components/schemas/Problem" }, left.body)]).toEqual([503, []]);
});
