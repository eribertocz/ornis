// The invented pages of the console of Ornis and of the modules, on one port of the loopback. A
// page is a function of the request; without one the answer is an empty page.

import { createServer } from "node:https";

export class Site {
  constructor(authority, port) {
    this.port = port;
    this.pages = new Map();
    this.server = createServer({ cert: authority.leaf, key: authority.key }, async (request, answer) => {
      const url = new URL(request.url, `https://${request.headers.host}`);
      const page = this.pages.get(`${url.hostname}${url.pathname}`);
      const text = page ? await page(url, request, answer) : "<!doctype html><title>module</title>";
      answer.writeHead(200, { "content-type": "text/html; charset=utf-8", "referrer-policy": "no-referrer", "cache-control": "no-store" }).end(text);
    });
  }

  open() {
    return new Promise((resolve) => this.server.listen(this.port, "127.0.0.1", resolve));
  }

  close() {
    this.server.closeAllConnections();
    return new Promise((resolve) => this.server.close(resolve));
  }
}
