// One HTTPS exchange with a program that listens on the loopback of this computer.

import { request } from "node:https";

/** The JSON of `text`, or `undefined`. */
export function json(text) {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/**
 * Send one request to `127.0.0.1:port` with the certificate name `host`. `from` is the loopback
 * address that sends it, so that a test can be several sources. A request that could not be made
 * gives the status 0.
 */
export function exchange({ host, port, method = "GET", path, headers = {}, body, ca, from }) {
  return new Promise((resolve) => {
    const failed = (error) => resolve({ status: 0, headers: {}, text: String(error?.code ?? error) });
    const options = { host: "127.0.0.1", port, servername: host, method, path, ca, localAddress: from, headers: { host: `${host}:${port}`, ...headers }, agent: false };
    const sent = request(options, (answer) => {
      const chunks = [];
      answer.on("data", (chunk) => chunks.push(chunk));
      answer.on("error", failed);
      answer.on("end", () => {
        const text = Buffer.concat(chunks).toString("utf8");
        resolve({ status: answer.statusCode, headers: answer.headers, text, body: json(text) });
      });
    });
    sent.on("error", failed);
    sent.setTimeout(60000, () => sent.destroy(new Error("timeout")));
    sent.end(body);
  });
}
