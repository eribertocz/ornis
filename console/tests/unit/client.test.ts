import { describe, expect, test } from "vitest";
import { SHAPES } from "../../generated/interface";
import { Client, RETRY } from "../../src/client/client";
import { Feed, REFRESH } from "../../src/client/feed";
import { fits } from "../../src/client/shape";
import { SILENCE, Watch } from "../../src/client/watch";
import { Console } from "../../src/logic/console";
import { rhythmOf } from "../../src/logic/home";
import { AVAILABLE } from "../../src/logic/available";
import { example, Fake, installation, settle, task } from "./support";

const HOME = "GET /api/1/installation";
const SESSION = "GET /api/1/session";
const BACKUPS = "POST /api/1/backups";
const TASK = task().task;
const problem = (status: number, over = {}): { status: number; body: unknown } => ({
  status,
  body: { status, code: null, text: null, parameters: {}, identifier: "a".repeat(32), ...over },
});

describe("the answers", () => {
  test("arc_3_2 every example of the document has the shape of its schema, and another form has not", () => {
    expect(fits(installation(), SHAPES.Installation)).toBe(true);
    expect(fits({ ...installation(), version: 3 }, SHAPES.Installation)).toBe(false);
    expect(fits({ ...installation(), task: { task: "x" } }, SHAPES.Installation)).toBe(false);
    expect(fits([], SHAPES.Installation)).toBe(false);
    const { clock: _, ...without } = installation();
    expect(fits(without, SHAPES.Installation)).toBe(false);
    expect(fits({ ...installation(), later: 1 }, SHAPES.Installation)).toBe(true);
  });

  test("arc_3_2 a moment that no calendar has is refused", () => {
    for (const checked of ["2026-13-01T00:00:00-04:00", "2026-02-30T00:00:00-04:00", "2026-12-23T25:00:00-04:00", "yesterday"]) {
      expect(fits({ ...installation(), checked }, SHAPES.Installation), checked).toBe(false);
    }
    expect(fits({ ...installation(), services: [] }, SHAPES.Installation)).toBe(false);
  });

  test("arc_3_2 an address that is not https is refused, so no link runs a script", () => {
    const versions = example<object>("getVersions");
    for (const download of ["javascript:alert(1)", "http://example.com", "data:text/html,x", "https://a b", " https://a"]) {
      expect(fits({ ...versions, download }, SHAPES.Versions), download).toBe(false);
    }
  });

  test("arc_3_1 the client gives the failure of each status", async () => {
    const fake = new Fake().reply(HOME, problem(401, { session: "ended" }));
    const client = new Client(fake);
    expect(await client.read("getInstallation")).toEqual({ kind: "signed-out", reason: "ended" });
    fake.reply(HOME, problem(403));
    expect(await client.read("getInstallation")).toEqual({ kind: "not-allowed" });
    fake.reply(HOME, { status: 200, body: "<html>" });
    expect(await client.read("getInstallation")).toEqual({ kind: "unreachable" });
    fake.reply(HOME, { status: 502, body: undefined });
    expect(await client.read("getInstallation")).toEqual({ kind: "problem", problem: null });
  });
});

describe("the orders", () => {
  test("adm_1_7 an order carries the token of the session and an identifier of its own", async () => {
    const fake = new Fake().reply(BACKUPS, { status: 202, body: task() });
    const client = new Client(fake);
    client.useToken("secret");
    expect(await client.order("startBackup")).toEqual({ kind: "task", task: TASK });
    await client.order("startBackup");
    const headers = fake.sent(BACKUPS).map((request) => request.headers);
    expect(headers.map((one) => one["Ornis-Session"])).toEqual(["secret", "secret"]);
    expect(new Set(headers.map((one) => one["Ornis-Order"])).size).toBe(2);
    expect(fake.requests.every((request) => !request.path.includes("secret"))).toBe(true);
  });

  test("adm_1_7 when the answer is lost, the order is never sent again: the browser asks what became of it", async () => {
    const order = "0".repeat(31) + "1";
    const fake = new Fake().reply(BACKUPS, "lost").reply(`GET /api/1/orders/${order}`, "lost");
    const told: boolean[] = [];
    const outcome = new Client(fake).order("startBackup", {}, (lost) => told.push(lost));
    await fake.pass(3 * RETRY);
    fake.reply(`GET /api/1/orders/${order}`, { body: { state: "accepted", task: TASK, problem: null } });
    await fake.pass(RETRY);
    expect(await outcome).toEqual({ kind: "task", task: TASK });
    expect([fake.sent(BACKUPS).length, told]).toEqual([1, [true, false]]);
    // The page asks by itself: it is no use of the session (ADM-1.4).
    expect(fake.sent(`GET /api/1/orders/${order}`).every((request) => request.headers["Ornis-Background"] === "1")).toBe(true);
  });

  test("adm_1_7 case_17b an order still being handled is asked again, and a refused one says its error", async () => {
    const path = `GET /api/1/orders/${"0".repeat(31)}1`;
    const fake = new Fake().reply(BACKUPS, "lost").reply(path, { body: { state: "pending", task: null, problem: null } });
    const told: boolean[] = [];
    const outcome = new Client(fake).order("startBackup", {}, (lost) => told.push(lost));
    await fake.pass(2 * RETRY);
    const busy = problem(409, { code: "ORN_ADM_BUSY" }).body;
    fake.reply(path, { body: { state: "refused", task: null, problem: busy } });
    await fake.pass(RETRY);
    expect(await outcome).toEqual({ kind: "problem", problem: busy });
    expect([fake.sent(BACKUPS).length, told.at(-1)]).toEqual([1, false]);
  });

  test("adm_1_7 adm_1_8 a refusal that arrives later asks for the fresh sign-in too", async () => {
    const refusal = problem(403, { code: "ORN_ACS_CONFIRMATION_REQUIRED" }).body;
    const fake = new Fake().reply(BACKUPS, "lost").reply(`GET /api/1/orders/${"0".repeat(31)}1`, { body: { state: "refused", task: null, problem: refusal } });
    expect(await new Client(fake).order("startBackup")).toEqual({ kind: "confirm" });
  });

  test("adm_1_7 an order that never arrived says that nothing changed", async () => {
    const fake = new Fake().reply(BACKUPS, "lost").reply(`GET /api/1/orders/${"0".repeat(31)}1`, { body: { state: "unknown", task: null, problem: null } });
    expect(await new Client(fake).order("startBackup")).toEqual({ kind: "never-arrived" });
  });
});

describe("what a page knows", () => {
  const feedOf = (fake: Fake): Feed<"getInstallation"> => new Feed(new Client(fake), fake, "getInstallation", {}, () => undefined);

  test("adm_2_3 it is read again every 30 seconds, marked as not of the person, only while it is seen", async () => {
    const fake = new Fake().reply(HOME, { body: installation() });
    const feed = feedOf(fake);
    await feed.refresh();
    await fake.pass(REFRESH);
    expect(fake.sent(HOME).map((request) => request.headers)).toEqual([{}, { "Ornis-Background": "1" }]);
    fake.seen = false;
    await fake.pass(4 * REFRESH);
    expect(fake.sent(HOME)).toHaveLength(2);
    fake.seen = true;
    await fake.pass(RETRY);
    expect(fake.sent(HOME)).toHaveLength(3);
    feed.close();
    await fake.pass(4 * REFRESH);
    expect(fake.sent(HOME)).toHaveLength(3);
  });

  test("arc_3_3 it is read more often while a task runs, so that its progress moves", async () => {
    const fake = new Fake().reply(HOME, { body: { ...installation(), task: task() } });
    const feed = new Feed(new Client(fake), fake, "getInstallation", {}, () => undefined, rhythmOf);
    await feed.refresh();
    await fake.pass(10_000);
    expect(fake.sent(HOME)).toHaveLength(3);
    fake.reply(HOME, { body: installation() });
    await fake.pass(5_000);
    await fake.pass(20_000);
    expect(fake.sent(HOME)).toHaveLength(4);
  });

  test("exp_2_2 with the connection lost, what was known stays, and the page recovers by itself", async () => {
    const fake = new Fake().reply(HOME, { body: installation() });
    const feed = feedOf(fake);
    await feed.refresh();
    fake.reply(HOME, "lost");
    await fake.pass(REFRESH);
    expect(feed.known.get()).toMatchObject({ status: "ready", lost: true });
    fake.reply(HOME, { body: installation() });
    await fake.pass(RETRY);
    expect(feed.known.get()).toMatchObject({ status: "ready", lost: false });
  });

  test("exp_2_2 a page that never loaded says so, keeps trying, and shows the data when it comes", async () => {
    const fake = new Fake().reply(HOME, "lost");
    const feed = feedOf(fake);
    await feed.refresh();
    expect(feed.known.get()).toEqual({ status: "failed" });
    fake.reply(HOME, { body: installation() });
    await fake.pass(RETRY);
    expect(feed.known.get().status).toBe("ready");
  });
});

describe("the progress of a task", () => {
  const READ = `GET /api/1/tasks/${TASK}`;
  const watchOf = (fake: Fake): Watch => new Watch(new Client(fake), fake, TASK, () => undefined);
  const say = (fake: Fake, name: string, data: unknown): void => fake.streams.at(-1)?.listener.event(name, JSON.stringify(data));

  test("arc_3_3 the state, then each event, then nothing more once it ends", async () => {
    const fake = new Fake().reply(READ, { body: task() });
    const watch = watchOf(fake);
    await watch.start();
    expect(fake.streams[0]?.path).toBe(`/api/1/tasks/${TASK}/events`);
    say(fake, "task", task({ seconds_left: 7 }));
    expect(watch.watched.get()).toMatchObject({ status: "ready", task: { seconds_left: 7 } });
    say(fake, "task", { broken: true });
    say(fake, "task", task({ task: "f".repeat(32), seconds_left: 1 }));
    expect(watch.watched.get()).toMatchObject({ task: { seconds_left: 7 } });
    say(fake, "task", task({ state: "finished" }));
    expect(fake.streams[0]?.open).toBe(false);
    await fake.pass(4 * SILENCE);
    expect(fake.requests).toHaveLength(1);
  });

  test("arc_3_3 a broken stream asks again every 5 seconds and goes on alone", async () => {
    const fake = new Fake().reply(READ, { body: task() });
    const watch = watchOf(fake);
    await watch.start();
    say(fake, "alive", {});
    fake.reply(READ, "lost");
    fake.streams[0]?.listener.broken();
    await settle();
    expect(watch.watched.get()).toMatchObject({ status: "ready", lost: true });
    await fake.pass(2 * RETRY);
    fake.reply(READ, { body: task({ seconds_left: 3 }) });
    await fake.pass(RETRY);
    expect(watch.watched.get()).toMatchObject({ lost: false, task: { seconds_left: 3 } });
    expect(fake.requests.every((request) => request.method === "GET")).toBe(true);
  });

  test("arc_3_3 a stream that breaks before its first event is told at once", async () => {
    const fake = new Fake().reply(READ, { body: task() });
    const watch = watchOf(fake);
    await watch.start();
    fake.reply(READ, "lost");
    fake.streams[0]?.listener.broken();
    await settle();
    expect(watch.watched.get()).toMatchObject({ status: "ready", lost: true });
  });

  test("arc_3_3 a stream that stays silent, or never works, is asked again without haste", async () => {
    const fake = new Fake().reply(READ, { body: task() });
    await watchOf(fake).start();
    await fake.pass(SILENCE - 1);
    expect(fake.streams).toHaveLength(1);
    await fake.pass(1);
    expect(fake.streams).toHaveLength(2);
    fake.streams[1]?.listener.broken();
    await settle();
    expect(fake.streams).toHaveLength(2);
    await fake.pass(RETRY);
    expect(fake.streams).toHaveLength(3);
  });
});

describe("the console", () => {
  function consoleAt(fake: Fake, path = "/"): { console: Console; went: string[] } {
    const went: string[] = [];
    const place = { go: (to: string) => went.push(`go ${to}`), rename: (to: string) => went.push(`rename ${to}`), leave: (to: string) => went.push(`leave ${to}`), beside: (to: string) => went.push(`beside ${to}`) > 0 };
    return { console: new Console(fake, place, path, ["en"], AVAILABLE), went };
  }
  const session = (over = {}): { body: unknown } => ({ body: { ...example<object>("getSession"), ...over } });

  test("adm_1_1 an administrator enters, a reader does not, and an auditor reads only the record", async () => {
    const enter = async (roles: readonly string[], path = "/"): Promise<unknown> => {
      const { console, went } = consoleAt(new Fake().reply(SESSION, session({ roles })), path);
      await console.enter();
      return [console.entrance.get().status, console.page.get().name, went];
    };
    expect(await enter(["administrator"])).toEqual(["in", "home", []]);
    expect(await enter(["administrator", "auditor"])).toEqual(["in", "home", []]);
    expect(await enter(["reader"])).toEqual(["refused", "home", []]);
    expect(await enter([])).toEqual(["refused", "home", []]);
    // Case 24: the record is their entrance, whatever the address was.
    expect(await enter(["auditor"])).toEqual(["in", "record", ["rename /record"]]);
    expect(await enter(["auditor"], "/services")).toEqual(["in", "record", ["rename /record"]]);
    expect(await enter(["auditor"], "/record")).toEqual(["in", "record", []]);
  });

  test("adm_1_1 a page that is refused reads the session once, and ends in the page that says so", async () => {
    const fake = new Fake().reply(SESSION, session()).reply(HOME, problem(403));
    const { console } = consoleAt(fake);
    await console.enter();
    const feeds = [console.feed("getInstallation"), console.feed("getInstallation")];
    await fake.pass(10 * REFRESH);
    expect(console.entrance.get().status).toBe("refused");
    expect([fake.sent(SESSION).length, fake.sent(HOME).length]).toEqual([2, 2]);
    for (const feed of feeds) feed.close();
  });

  test("adm_1_1 case_24 who is only an auditor since a moment ago is taken to the record", async () => {
    const fake = new Fake().reply(SESSION, session()).reply(HOME, problem(403));
    const { console, went } = consoleAt(fake);
    await console.enter();
    fake.reply(SESSION, session({ roles: ["auditor"] }));
    console.feed("getInstallation");
    await fake.pass(REFRESH);
    expect([console.entrance.get().status, console.page.get().name, went]).toEqual(["in", "record", ["rename /record"]]);
    expect(fake.sent(SESSION)).toHaveLength(2);
  });

  test("exp_2_2 the first read of the session that fails is tried again by itself", async () => {
    const fake = new Fake().reply(SESSION, "lost");
    const { console } = consoleAt(fake);
    await console.enter();
    expect(console.entrance.get().status).toBe("failed");
    await fake.pass(RETRY);
    fake.reply(SESSION, session());
    await fake.pass(RETRY);
    expect([console.entrance.get().status, fake.sent(SESSION).length]).toEqual(["in", 3]);
  });

  test("adm_6_6 case_7i a record that changed is not reviewed: the page says so and reads it again", async () => {
    const review = "POST /api/1/record/review";
    const fake = new Fake().reply(review, problem(409, { code: "ORN_ADM_ORDER_REFUSED" }));
    const { console } = consoleAt(fake, "/record");
    await console.run({ do: "review-record", head: "a".repeat(64) });
    expect(fake.sent(review)[0]?.body).toEqual({ head: "a".repeat(64) });
    expect([console.trouble.get()?.happened, console.changed.get()]).toEqual(["The record changed while you were reading it", 1]);
  });

  test("arc_3_3 an order goes to the page of its task, and a second press sends nothing", async () => {
    const fake = new Fake().reply(SESSION, session()).reply(BACKUPS, { status: 202, body: task() });
    const { console, went } = consoleAt(fake);
    await console.enter();
    await Promise.all([console.run({ do: "back-up" }), console.run({ do: "back-up" })]);
    expect(went).toEqual([`go /tasks/${TASK}`]);
    expect(fake.sent(BACKUPS)).toHaveLength(1);
  });

  test("adm_1_8 a confirmed order is asked first, then leaves for the sign-in and sends nothing else", async () => {
    const devices = "POST /api/1/address/devices";
    const fake = new Fake().reply(devices, problem(403, { code: "ORN_ACS_CONFIRMATION_REQUIRED" }));
    const { console, went } = consoleAt(fake);
    await console.run({ do: "ask-devices", network: "Oficina" });
    expect([console.question.get()?.title, fake.requests]).toEqual(["Allow other devices?", []]);
    await console.run({ do: "open-devices" });
    expect(went).toEqual(["leave /confirmation"]);
    await console.run({ do: "open-devices" });
    expect(fake.sent(devices)).toHaveLength(1);
  });

  test("adm_2_6 signing out ends the session here and then in the provider", async () => {
    const { console, went } = consoleAt(new Fake().reply(SESSION, session()).reply("DELETE /api/1/session", { status: 204, body: undefined }));
    await console.enter();
    await console.signOut();
    expect([console.entrance.get(), went]).toEqual([{ status: "out", reason: "left" }, ["leave /sign-out"]]);
  });

  test("adm_2_6 signing out covers the page at once, and is tried until the session is closed", async () => {
    const fake = new Fake().reply(SESSION, session()).reply("DELETE /api/1/session", problem(500));
    const { console, went } = consoleAt(fake);
    await console.enter();
    void console.signOut();
    expect(console.entrance.get()).toEqual({ status: "leaving" });
    await fake.pass(2 * RETRY);
    expect([console.entrance.get().status, went]).toEqual(["leaving", []]);
    fake.reply("DELETE /api/1/session", { status: 204, body: undefined });
    await fake.pass(RETRY);
    expect([console.entrance.get().status, went]).toEqual(["out", ["leave /sign-out"]]);
  });

  test("exp_4_4 the language without a connection says that it was lost", async () => {
    const fake = new Fake().reply("PUT /api/1/session/language", "lost");
    const { console } = consoleAt(fake);
    void console.speak("es");
    await settle();
    expect(console.speaking.get()).toBe("lost");
  });

  test("exp_4_4 the language is sent to ornis, and goes back when it was not accepted", async () => {
    const language = "PUT /api/1/session/language";
    const fake = new Fake().reply(language, { status: 204, body: undefined });
    const { console } = consoleAt(fake);
    await console.speak("es");
    expect([console.texts.get().language, fake.sent(language)[0]?.body]).toEqual(["es", { language: "es" }]);
    fake.reply(language, problem(500));
    await console.speak("en");
    expect(console.texts.get().language).toBe("es");
    expect(console.trouble.get()?.actions.map((action) => action.label)).toEqual(["Crear informe de diagnóstico"]);
  });

  test("adm_2_7 a notice that was refused can come back", async () => {
    const answer = `/api/1/notices/${"1".repeat(32)}/answer`;
    const fake = new Fake().reply(`PUT ${answer}`, { status: 204, body: undefined }).reply(`DELETE ${answer}`, { status: 204, body: undefined });
    const { console } = consoleAt(fake);
    await console.run({ do: "answer-notice", notice: "1".repeat(32), answer: "not_wanted" });
    expect(console.toast.get()?.text).toBe("Noted in the record. We will not remind you.");
    console.toast.get()?.undo?.();
    await settle();
    expect([fake.sent(`DELETE ${answer}`).length, console.toast.get()?.text, console.changed.get()]).toEqual([1, "Undone", 2]);
    await fake.pass(6_000);
    expect(console.toast.get()).toBeNull();
  });
});
