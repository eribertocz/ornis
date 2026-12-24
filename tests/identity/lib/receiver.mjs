// The invented address of the sign-out notices of a module (IDP-7.8): it keeps what arrives and
// when, and can be stopped and opened again at the same port.

import { createServer } from "node:https";
import { claims } from "./tokens.mjs";
import { secret } from "./evidence.mjs";

export class Receiver {
  constructor(authority, port) {
    this.authority = authority;
    this.port = port;
    this.notices = [];
    this.answer = 200;
  }

  /** The address that the client of the module publishes. */
  get address() {
    return `https://localhost:${this.port}/backchannel-logout`;
  }

  /** Listen. */
  open() {
    this.server = createServer({ cert: this.authority.leaf, key: this.authority.key }, (request, answer) => {
      let text = "";
      request.on("data", (chunk) => {
        text += chunk;
      });
      request.on("end", () => {
        const token = secret(new URLSearchParams(text).get("logout_token"));
        this.notices.push({ at: Date.now(), claims: token ? claims(token) : undefined });
        answer.writeHead(this.answer).end();
      });
    });
    return new Promise((resolve) => this.server.listen(this.port, "127.0.0.1", resolve));
  }

  /** Stop listening, as a module that is stopped. */
  close() {
    if (!this.server) {
      return undefined;
    }
    this.server.closeAllConnections();
    const { server } = this;
    this.server = undefined;
    return new Promise((resolve) => server.close(resolve));
  }

  /** The notices about the person `subject` since `begun`. */
  about(subject, begun = 0) {
    return this.notices.filter((notice) => notice.claims?.sub === subject && notice.at >= begun);
  }
}
