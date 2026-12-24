/** The surroundings of the console in a real browser. */

import type { Answer, Listener, Request, Surroundings } from "./surroundings";

const JSON_TYPE = /^application\/(?:problem\+)?json\b/;

async function send(request: Request): Promise<Answer> {
  const withBody = request.body !== undefined;
  const response = await fetch(request.path, {
    method: request.method,
    headers: { Accept: "application/json", ...(withBody ? { "Content-Type": "application/json" } : {}), ...request.headers },
    ...(withBody ? { body: JSON.stringify(request.body) } : {}),
    cache: "no-store",
    credentials: "same-origin",
    // The interface never redirects: an answer that does is not of `ornis`.
    redirect: "error",
    signal: AbortSignal.timeout(request.patience),
  });
  const text = await response.text();
  const isJson = JSON_TYPE.test(response.headers.get("Content-Type") ?? "");
  return { status: response.status, body: isJson ? parse(text) : undefined };
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

function listen(path: string, names: readonly string[], listener: Listener): () => void {
  const source = new EventSource(path);
  for (const name of names) {
    source.addEventListener(name, (event: MessageEvent<unknown>) => listener.event(name, String(event.data)));
  }
  source.addEventListener("error", () => {
    source.close();
    listener.broken();
  });
  return () => source.close();
}

function after(milliseconds: number, call: () => void): () => void {
  const timer = setTimeout(call, milliseconds);
  return () => clearTimeout(timer);
}

function identifier(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** The network, the clock and the randomness of the browser. */
export const BROWSER: Surroundings = {
  send,
  listen,
  seconds: () => performance.now() / 1000,
  after,
  identifier,
  visible: () => document.visibilityState === "visible",
};
