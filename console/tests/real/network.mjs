// The network of the tests with the real server: a proxy that leads each name to a port of this computer, so that every engine sees
// the names and the addresses of an installation; the page of the provider; and a page of somebody else on the same domain.
import { createServer, request as ask } from "node:http";
import { createServer as createSecureServer } from "node:https";
import { connect } from "node:net";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { env } from "node:process";
import { fileURLToPath } from "node:url";

const PAGES = fileURLToPath(new URL("../../dist", import.meta.url));

/** Listens on a free port of this computer, and gives it. */
async function portOf(server) {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return server.address().port;
}

/** The real console, in its own process, and what a test asks of it. */
class RealConsole {
  #waiting = [];

  async start(installation) {
    const program = env.ORNIS_BROWSER_CONSOLE;
    if (!program) throw new Error("ORNIS_BROWSER_CONSOLE is not the program `browser_console` of `crates/ornis`");
    this.process = spawn(program, [PAGES, installation], { stdio: ["pipe", "pipe", "inherit"] });
    createInterface({ input: this.process.stdout }).on("line", (line) => this.#waiting.shift()?.resolve(JSON.parse(line)));
    this.process.once("exit", () => this.#waiting.forEach(({ reject }) => reject(new Error("the console ended"))));
    Object.assign(this, await this.#next());
    return this;
  }

  #next() {
    return new Promise((resolve, reject) => this.#waiting.push({ resolve, reject }));
  }

  async ask(what, details = {}) {
    const answer = this.#next();
    this.process.stdin.write(`${JSON.stringify({ do: what, ...details })}\n`);
    return (await answer).answer;
  }
}

/** Everything that a browser of the tests reaches. */
export class Network {
  /** Who signs in at the provider; null for a person who presses "Cancel". */
  person = "eva";
  /** The pages of the provider that the browser was sent to, but for that of a sign-in. */
  visited = [];
  /** The page of somebody else at `https://other.acme.example`. */
  hostile = "<!doctype html><title>other</title>";
  /** What happened, each with the milliseconds since the beginning. */
  notes = [];
  #began = performance.now();
  #connections = 0;
  #sockets = new Set();
  #isCut = false;

  note(what) {
    this.notes.push(`${Math.round(performance.now() - this.#began)} ms: ${what.trim()}`);
  }

  async start(installation) {
    this.console = await new RealConsole().start(installation);
    this.origin = `https://${this.console.host}:7443`;
    const { certificate: cert, key } = this.console.tls;
    this.provider = createSecureServer({ cert, key }, (request, response) => void this.#signIn(request, response));
    this.other = createSecureServer({ cert, key }, (_, response) => response.writeHead(200, { "content-type": "text/html" }).end(this.hostile));
    this.ports = { [`${this.console.host}:7443`]: this.console.port, [new URL(this.console.issuer).host]: await portOf(this.provider), "other.acme.example:443": await portOf(this.other) };
    // Without TLS there is only port 80 of Ceyx's name (NET-4.5).
    this.proxy = createServer((asked, response) => {
      const { host, pathname } = new URL(asked.url);
      if (host !== "acme.example") return void response.writeHead(403).end();
      ask({ port: this.console.guide, path: pathname, method: asked.method, headers: asked.headers }, (answer) => {
        response.writeHead(answer.statusCode, answer.headers);
        answer.pipe(response);
      }).end();
    });
    this.proxy.on("connect", (request, socket, head) => this.#lead(request.url, socket, head));
    this.address = `http://127.0.0.1:${await portOf(this.proxy)}`;
    return this;
  }

  #lead(name, socket, head) {
    const port = this.ports[name];
    const own = (this.#connections += 1);
    this.note(`connection ${own} to ${name}`);
    if (port === undefined || (this.#isCut && port === this.console.port)) return socket.destroy();
    const there = connect(port, "127.0.0.1", () => {
      socket.write("HTTP/1.1 200 Connection established\r\n\r\n");
      there.write(head);
      there.pipe(socket).pipe(there);
    });
    for (const [one, another] of [[socket, there], [there, socket]]) {
      if (port === this.console.port) this.#sockets.add(one);
      const side = one === socket ? "the browser" : "the server";
      one.on("error", (error) => (this.note(`connection ${own}: ${side}: ${error.code}`), another.destroy()));
      one.on("end", () => this.note(`connection ${own}: ${side} ended it`));
      one.on("close", () => (this.#sockets.delete(one), another.destroy()));
    }
  }

  /** `ornis` ends and starts again, on the same computer. */
  async startAgain() {
    const port = await this.console.ask("start-again");
    this.ports[`${this.console.host}:7443`] = this.console.port = port;
  }

  /** Cut the way to the console, or open it again. */
  cut(isCut) {
    this.#isCut = isCut;
    if (isCut) for (const socket of this.#sockets) socket.destroy();
  }

  async #signIn(request, response) {
    const address = new URL(request.url, this.console.issuer);
    if (address.pathname !== "/authorize") {
      if (!address.pathname.endsWith(".ico")) this.visited.push(address.href);
      return response.writeHead(200, { "content-type": "text/html" }).end("<!doctype html><title>provider</title>");
    }
    const back = new URL(address.searchParams.get("redirect_uri"));
    if (this.person === null) {
      back.search = new URLSearchParams({ error: "access_denied", error_description: "<img src=x onerror=alert(1)>", state: address.searchParams.get("state") });
    }
    const location = this.person === null ? back.href : await this.console.ask("sign-in", { address: address.href, as: this.person });
    response.writeHead(303, { location }).end();
  }

  stop() {
    for (const server of [this.proxy, this.provider, this.other]) server.close(), server.closeAllConnections();
    this.console.process.stdin.end();
  }
}
