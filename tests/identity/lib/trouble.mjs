// What went wrong in a page, for the error of a test that waited for something in vain: its requests that failed or are
// still open and the errors of its console. No code, no token and no identifier leaves it (ENG-1.15).

import { hide } from "./evidence.mjs";

/** The most lines of each kind. */
const MOST = 10;
/** The beginning of a path that is a word of the program and never a value: what follows it may be one. */
const WORDS = /^\/(?:_app\/.*|api\/[a-z-]+|[a-z-]+)/;

/** The path of `address` without its query; what may be a value in it is hidden. */
export function place(address) {
  let url;
  try {
    url = new URL(address);
  } catch {
    return "(hidden)";
  }
  if (!url.protocol.startsWith("http")) {
    return url.protocol;
  }
  const words = url.pathname.match(WORDS)?.[0] ?? "/";
  return words.length === url.pathname.length ? words : `${words.replace(/\/$/, "")}/(hidden)`;
}

/** An error of the console: its first line, where each address is its place and each long word with a digit is hidden. */
function line(text) {
  const first = hide(text).split("\n")[0].replace(/\bhttps?:\/\/[^\s"'<>]+/g, place);
  return first.replace(/[\w.~+=-]{16,}/g, (word) => (/\d/.test(word) ? "(hidden)" : word)).slice(0, 200);
}

/** The troubles of `page` from now on. */
export class Trouble {
  constructor(page) {
    this.forget();
    page.on("request", (request) => this.open.set(request, Date.now()));
    page.on("requestfinished", (request) => this.open.delete(request));
    page.on("requestfailed", (request) => {
      this.open.delete(request);
      this.failed.push(`${request.method()} ${place(request.url())} ${request.failure()?.errorText.match(/net::\w+/)?.[0] ?? "failed"}`);
    });
    page.on("response", (response) => {
      if (response.status() >= 400) {
        this.failed.push(`${response.request().method()} ${place(response.url())} ${response.status()}`);
      }
    });
    page.on("console", (message) => message.type() === "error" && this.errors.push(line(message.text())));
    page.on("pageerror", (error) => this.errors.push(line(String(error?.message ?? error))));
  }

  /** Begin again, for another page. */
  forget() {
    this.open = new Map();
    this.failed = [];
    this.errors = [];
  }

  /** All of it in one line. */
  told() {
    const waiting = [...this.open].map(([request, begun]) => `${request.method()} ${place(request.url())} for ${((Date.now() - begun) / 1000).toFixed(1)} s`);
    const list = (name, lines) => `${name}: ${lines.length === 0 ? "none" : lines.slice(-MOST).join(", ")}`;
    return [list("open requests", waiting), list("failed requests", this.failed), list("errors of its console", this.errors)].join("; ");
  }
}
