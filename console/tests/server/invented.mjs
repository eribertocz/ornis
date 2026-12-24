// The invented server of the tests. It answers what the document of the interface says, its examples
// first, and refuses a request that the document does not have. A test changes its answers, makes it
// fail or be slow, and cuts the connection. It is never part of the product.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { CONSOLE, read, readFromRepository } from "../../scripts/files.mjs";
import { operationsOf } from "../../scripts/generate/interface.mjs";
import { problems } from "./schema.mjs";

const DOCUMENT = JSON.parse(readFromRepository("crates/ornis-console/openapi.json"));
const HEADERS = JSON.parse(read("security-headers.json"));
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".woff": "font/woff" };
const PROBLEM = "application/problem+json";

const routes = operationsOf(DOCUMENT).map(([name, method, path, operation]) => ({
  name,
  method,
  operation,
  names: [...path.matchAll(/\{([a-z]+)\}/g)].map((found) => found[1]),
  pattern: new RegExp(`^${path.replaceAll(/\{[a-z]+\}/g, "([^/]+)")}$`),
}));

const successOf = (operation) => Object.entries(operation.responses).find(([status]) => /^[23]/.test(status));

/** A copy of the example of an operation, to answer with it or to change it. */
export function example(name) {
  const { operation } = routes.find((route) => route.name === name);
  return structuredClone(successOf(operation)[1].content?.["application/json"]?.example);
}

/** A copy of the example of an error, such as `Busy`. */
export function errorExample(name) {
  return structuredClone(DOCUMENT.components.responses[name].content[PROBLEM].example);
}

/** A server that a test commands. */
export class InventedServer {
  received = [];
  answers = new Map();
  delays = new Map();
  streams = new Set();
  sockets = new Set();
  orders = new Map();
  /** The operations whose answer the connection loses. */
  losing = new Map();
  isCut = false;
  /** Every request, those of files too, to tell what a page that hung was waiting for. */
  heard = [];
  /** What went wrong while answering: a test that finds any fails. */
  defects = [];

  /**
   * `folder` is the build to serve: that of the product, or that of the sketch with every page. With
   * `Cross-Origin-Opener-Policy` a browser changes its context at the first page, and then forgets
   * the theme that the driver of the tests gave it: only the test of the headers asks for it.
   */
  constructor(folder = "dist-sketch", openerPolicy = false) {
    this.folder = folder;
    this.headers = Object.entries(HEADERS).filter(([name]) => openerPolicy || name !== "Cross-Origin-Opener-Policy");
  }

  async start() {
    this.server = createServer((request, response) => {
      this.serve(request, response).catch((defect) => {
        this.defects.push(String(defect));
        response.destroy();
      });
    });
    this.server.on("connection", (socket) => {
      if (this.isCut) socket.destroy();
      this.sockets.add(socket);
      socket.on("close", () => this.sockets.delete(socket));
    });
    await new Promise((resolve) => this.server.listen(0, "127.0.0.1", resolve));
    this.address = `http://127.0.0.1:${this.server.address().port}`;
    return this;
  }

  async stop() {
    this.cut();
    await new Promise((resolve) => this.server.close(resolve));
  }

  /** Answers an operation with this body, or with what this function gives for the request. */
  answer(name, body) {
    this.answers.set(name, body);
    return this;
  }

  /** Changes the example that an operation answers. */
  change(name, edit) {
    const body = this.answers.get(name) ?? example(name);
    edit(body);
    return this.answer(name, body);
  }

  /** Answers an operation with an error of the document. */
  refuse(name, error, edit = () => undefined) {
    const problem = errorExample(error);
    edit(problem);
    return this.answer(name, { refusal: problem });
  }

  /** Waits before the answer of an operation. */
  slow(name, milliseconds) {
    this.delays.set(name, milliseconds);
    return this;
  }

  /**
   * Loses the answers of an operation: the order arrives (`after`), or never does (`before`). A
   * browser may send a request again by itself when a kept connection breaks, so both hold until
   * the end of the test.
   */
  lose(name, when) {
    this.losing.set(name, when);
    return this;
  }

  /** Cuts every connection, and accepts no other until `restore`. */
  cut() {
    this.isCut = true;
    for (const socket of this.sockets) socket.destroy();
  }

  restore() {
    this.isCut = false;
  }

  /** Tells the pages that watch a task what it is now. */
  tell(task) {
    this.answer("getTask", task);
    for (const stream of this.streams) this.event(stream, task);
  }

  /** The requests of an operation. */
  requests(name) {
    return this.received.filter((request) => request.name === name);
  }

  event(stream, task) {
    this.verify("Task", task);
    stream.write(`event: task\ndata: ${JSON.stringify(task)}\n\n`);
  }

  verify(schema, body) {
    const found = problems(DOCUMENT, { $ref: `#/components/schemas/${schema}` }, body);
    if (found.length > 0) throw new Error(`the invented ${schema} is not of the document: ${found.join("; ")}`);
  }

  async serve(request, response) {
    this.heard.push(`${request.method} ${request.url}`);
    const { pathname, searchParams } = new URL(request.url, "http://localhost");
    for (const [name, value] of this.headers) response.setHeader(name, value);
    const route = routes.find((one) => one.method === request.method && one.pattern.test(pathname));
    if (!route) {
      await this.file(pathname, response);
      return;
    }
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const text = Buffer.concat(chunks).toString();
    const values = route.pattern.exec(pathname).slice(1).map(decodeURIComponent);
    const path = Object.fromEntries(route.names.map((name, index) => [name, values[index]]));
    const heard = { name: route.name, path, query: Object.fromEntries(searchParams), headers: request.headers, body: text === "" ? undefined : JSON.parse(text) };
    this.check(route, heard);
    await this.reply(route, heard, response);
  }

  /** A request that the document does not allow is a defect of the console: the test must fail. */
  check(route, heard) {
    for (const reference of route.operation.parameters ?? []) {
      const parameter = reference.$ref ? DOCUMENT.components.parameters[reference.$ref.split("/").at(-1)] : reference;
      const value = parameter.in === "header" ? heard.headers[parameter.name.toLowerCase()] : heard[parameter.in]?.[parameter.name];
      if (parameter.required && !value) throw new Error(`${route.name} came without ${parameter.name}`);
    }
    const body = route.operation.requestBody?.content["application/json"].schema;
    const found = body ? problems(DOCUMENT, body, heard.body) : heard.body === undefined ? [] : ["a body that nobody asked"];
    if (found.length > 0) throw new Error(`${route.name} came with ${found.join("; ")}`);
  }

  async reply(route, heard, response) {
    const losing = this.losing.get(route.name);
    if (losing === "before") return void response.destroy();
    const known = this.orders.get(heard.headers["ornis-order"]);
    // The same order again: the outcome of the first time, and nothing is done twice (ADM-1.7).
    if (known) return void (losing === "after" ? response.destroy() : this.send(route, known.body, response));
    this.received.push(heard);
    if (!this.allows(route)) return void this.send(route, { refusal: errorExample("NotAllowed") }, response);
    const wait = this.delays.get(route.name);
    if (wait) await new Promise((resolve) => setTimeout(resolve, wait));
    if (route.name === "watchTask") return void this.stream(response);
    const given = this.answers.get(route.name) ?? (route.name === "getOrder" ? this.stateOf(heard.path.order) : example(route.name));
    const body = typeof given === "function" ? given(heard) : given;
    this.remember(heard, body);
    if (losing === "after") return void response.destroy();
    this.send(route, body, response);
  }

  /** Whether the person of the session has a role that the document asks for (ADM-1.1). */
  allows(route) {
    const { roles } = route.operation["x-permission"];
    const session = this.answers.get("getSession") ?? example("getSession");
    if (roles.includes("anyone") || roles.includes("signed_in") || !session.roles) return true;
    return roles.some((role) => session.roles.includes(role));
  }

  /** What became of an order (ADM-1.7). */
  stateOf(order) {
    const { state = "unknown", task = null, problem = null } = this.orders.get(order) ?? {};
    return { state, task, problem };
  }

  remember(heard, body) {
    const order = heard.headers["ornis-order"];
    if (order) this.orders.set(order, { state: body?.refusal ? "refused" : "accepted", task: body?.task ?? null, problem: body?.refusal ?? null, body });
  }

  send(route, body, response) {
    response.setHeader("Cache-Control", "no-store");
    if (body?.refusal) {
      this.verify("Problem", body.refusal);
      response.writeHead(body.refusal.status, { "Content-Type": PROBLEM }).end(JSON.stringify(body.refusal));
      return;
    }
    const [status, success] = successOf(route.operation);
    const schema = success.content?.["application/json"]?.schema.$ref.split("/").at(-1);
    if (status === "303") {
      // In the place of the identity provider: a page of markup, because WebKit draws a plain text
      // with a stylesheet of its own, which the policy refuses.
      response.writeHead(200, { "Content-Type": TYPES[".html"] }).end(`<!doctype html><html lang="en"><title>${route.name}</title><h1>${route.name}</h1></html>`);
      return;
    }
    if (!schema) {
      response.writeHead(Number(status)).end();
      return;
    }
    // `raw` is for the tests of an answer that is not of the document.
    if (!body.raw) this.verify(schema, body);
    response.writeHead(Number(status), { "Content-Type": "application/json" }).end(JSON.stringify(body.raw ?? body));
  }

  stream(response) {
    response.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store" });
    this.streams.add(response);
    response.on("close", () => this.streams.delete(response));
    this.event(response, this.answers.get("getTask") ?? example("getTask"));
  }

  /** The files of the build; any other address is a page of the console. */
  async file(pathname, response) {
    if (pathname === "/favicon.ico") return void response.writeHead(204).end();
    const extension = extname(pathname);
    const known = pathname.startsWith("/assets/") && TYPES[extension];
    const path = known ? normalize(pathname) : "/index.html";
    try {
      const content = await readFile(join(CONSOLE, this.folder, path));
      response.writeHead(200, { "Content-Type": known ? TYPES[extension] : TYPES[".html"] }).end(content);
    } catch {
      response.writeHead(404).end();
    }
  }
}
