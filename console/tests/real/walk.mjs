// A person who gives the orders of the console to the real server, one operation at a time: what the page sends, and what comes back.
import { readFromRepository } from "../../scripts/files.mjs";
import { operationsOf } from "../../scripts/generate/interface.mjs";
import { problems } from "../server/schema.mjs";
import { expect } from "./support.mjs";

const DOCUMENT = JSON.parse(readFromRepository("crates/ornis-console/openapi.json"));
const OPERATIONS = operationsOf(DOCUMENT);

/** The names of every operation of the document. */
export const EVERY = OPERATIONS.map(([name]) => name);

/** What the page does for one request: with the token of its session, and an identifier of its own when it is an order. */
async function send([method, address, body]) {
  const headers = {};
  if (method !== "GET") {
    const { token } = await fetch("/api/1/session").then((response) => response.json());
    const order = [...crypto.getRandomValues(new Uint8Array(16))].map((byte) => byte.toString(16).padStart(2, "0")).join("");
    Object.assign(headers, { "ornis-session": token, "ornis-order": order });
  }
  if (body !== undefined) headers["content-type"] = "application/json";
  const response = await fetch(address, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  const text = await response.text();
  return { status: response.status, order: headers["ornis-order"], body: text === "" ? undefined : JSON.parse(text) };
}

/** The first event of a task, as the page hears it. */
async function listen(address) {
  const reader = (await fetch(address)).body.getReader();
  const decoder = new TextDecoder();
  let heard = "";
  while (!/\n\n/.test(heard)) {
    const { done, value } = await reader.read();
    if (done) break;
    heard += decoder.decode(value, { stream: true });
  }
  await reader.cancel();
  return heard;
}

export class Walk {
  /** The operations that were done, each with the answer that the document gives it. */
  done = new Set();

  constructor(page, network) {
    Object.assign(this, { page, network });
  }

  /** Asks the installation something that no browser does. */
  ask(what, details) {
    return this.network.console.ask(what, details);
  }

  /** What `name` answers, which is what the document says and no refusal. */
  async read(name, details = {}) {
    const answer = await this.#send(name, details);
    return this.#good(name, answer);
  }

  /** Gives the order `name`, that nobody confirms. */
  give(name, details) {
    return this.read(name, details);
  }

  /** The status and the body of `name`, whatever they are. */
  async #send(name, { path = {}, query = {}, body } = {}) {
    const [, method, pattern] = OPERATIONS.find(([own]) => own === name);
    const address = pattern.replaceAll(/\{([a-z]+)\}/g, (_, part) => encodeURIComponent(path[part]));
    const asked = new URLSearchParams(query).toString();
    return this.page.evaluate(send, [method.toUpperCase(), asked === "" ? address : `${address}?${asked}`, body]);
  }

  #good(name, answer) {
    const [, , , operation] = OPERATIONS.find(([own]) => own === name);
    const expected = Object.keys(operation.responses).find((status) => /^2/.test(status));
    expect(answer.status, `${name}: ${JSON.stringify(answer.body)}`).toBe(Number(expected));
    const schema = operation.responses[expected].content?.["application/json"]?.schema;
    expect(schema === undefined ? [] : problems(DOCUMENT, schema, answer.body), name).toEqual([]);
    this.done.add(name);
    this.order = answer.order;
    return answer.body;
  }

  /**
   * Gives the order `name`, which waits, and confirms it with a fresh sign-in, as the browser does: the identifier of its task, or
   * what its page takes of the answer.
   */
  async confirm(name, details) {
    const waits = await this.#send(name, details);
    expect([waits.status, waits.body?.code], name).toEqual([403, "ORN_ACS_CONFIRMATION_REQUIRED"]);
    // A token tells the second: this sign-in is later than the one before.
    await this.ask("advance", { seconds: 2 });
    const taken = this.page.waitForResponse((response) => response.url().endsWith("/api/1/confirmed")).then((response) => response.json());
    // Where the page goes, and nothing of the navigations before: the one of the fresh sign-in ends with another one at once.
    const begun = new Promise((resolve) => this.page.on("framenavigated", (frame) => /\/tasks\/[0-9a-f]{32}$/.test(frame.url()) && resolve(null)));
    // The one that does not come ends with the page.
    taken.catch(() => undefined);
    await this.page.goto(`${this.network.origin}/confirmation`);
    const confirmed = await Promise.race([taken, begun]);
    await expect(this.page.getByRole("heading", { level: 1 })).toBeVisible();
    for (const one of ["confirm", name]) this.done.add(one);
    // It was carried out once: nothing waits any more (ADM-1.8).
    const again = await this.page.request.get(`${this.network.origin}/confirmation`, { maxRedirects: 0 });
    expect([again.status(), again.headers().location], name).toEqual([303, "/"]);
    if (confirmed === null) return new URL(this.page.url()).pathname.split("/").at(-1);
    this.done.add("takeConfirmed");
    expect(problems(DOCUMENT, { $ref: "#/components/schemas/Confirmed" }, confirmed), name).toEqual([]);
    expect([confirmed.operation, confirmed.state], JSON.stringify(confirmed.problem)).toEqual([name, "done"]);
    return confirmed;
  }

  /** The task `task` once it ended, which ended well. */
  async ended(task) {
    await expect.poll(async () => (await this.read("getTask", { path: { task } })).state, { timeout: 20_000 }).not.toBe("running");
    const ended = await this.read("getTask", { path: { task } });
    expect(ended.state, JSON.stringify(ended.problem)).toBe("finished");
    return ended;
  }

  /** The first event of `task`, which is the task as `getTask` gives it. */
  async watch(task) {
    const heard = await this.page.evaluate(listen, `/api/1/tasks/${task}/events`);
    const [, data] = /^event: task\ndata: (.*)$/m.exec(heard);
    expect(problems(DOCUMENT, { $ref: "#/components/schemas/Task" }, JSON.parse(data))).toEqual([]);
    this.done.add("watchTask");
  }

  /** A backup, and its file as the restore offers it. */
  async backUp() {
    await this.ended((await this.give("startBackup")).task);
    return (await this.read("getRestoreFiles")).files[0];
  }

  /** Gives `file` with its sheet, and waits until it was read. */
  async check({ folder, file }) {
    await this.give("checkBackupFile", { body: { folder, file, ...(await this.ask("sheet")) } });
    await expect.poll(async () => (await this.read("getRestore")).checked?.state, { timeout: 20_000 }).toBe("ready");
  }
}
