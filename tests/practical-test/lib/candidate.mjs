// The candidate seen by the job: HTTPS to `<installation>-id.local:8443` on this computer,
// trusting only the root of the local authority, and the calls of the pinned administration
// interface with the static administration key.

import { readFileSync } from "node:fs";
import { request } from "node:https";
import { join } from "node:path";
import { INSTALLATION, WINDOWS } from "./program.mjs";

export const PROVIDER_HOST = `${INSTALLATION}-id.local`;
export const CLIENT_HOST = `${INSTALLATION}.local`;
export const ORIGIN = `https://${PROVIDER_HOST}:8443`;

/** `<data>` of the program (PRT-2.4). */
export function dataFolder() {
  return WINDOWS ? join(process.env.ProgramData || "C:\\ProgramData", "ornis-practical-test") : "/var/lib/ornis-practical-test";
}

/** The folder of the candidate's credentials (PRT-2.4). */
export function credentialsFolder(candidate) {
  return WINDOWS ? join(dataFolder(), candidate, "credentials") : join(dataFolder(), candidate, "files");
}

/** The pinned candidate of `spec/platform/practical-test.json`. */
export function pin(repository, candidate) {
  const pinned = JSON.parse(readFileSync(join(repository, "spec", "platform", "practical-test.json"), "utf8"));
  return pinned.candidates.find((entry) => entry.candidate === candidate);
}

/** One HTTPS exchange with the host `host` served on this computer at `port`. */
export function exchange({ host = PROVIDER_HOST, port = 8443, method = "GET", path, headers = {}, body, ca }) {
  return new Promise((resolve) => {
    const sent = request({ host: "127.0.0.1", port, servername: host, method, path, headers: { host: `${host}:${port}`, ...headers }, ca }, (answer) => {
      const chunks = [];
      answer.on("data", (chunk) => chunks.push(chunk));
      answer.on("end", () => resolve({ status: answer.statusCode, headers: answer.headers, body: Buffer.concat(chunks).toString("utf8") }));
    });
    sent.on("error", (error) => resolve({ status: 0, headers: {}, body: String(error) }));
    sent.setTimeout(30000, () => sent.destroy(new Error("timeout")));
    if (body !== undefined) {
      sent.write(body);
    }
    sent.end();
  });
}

/** The JSON of a text, or `undefined`. */
export function json(text) {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** `text` with every `{name}` of `values` filled. */
export function fill(text, values) {
  return text.replace(/\{([a-z_]+)\}/g, (whole, name) => (name in values ? values[name] : whole));
}

/** A JSON value with the placeholders of its strings filled. */
function fillValue(value, values) {
  if (typeof value === "string") {
    return fill(value, values);
  }
  if (Array.isArray(value)) {
    return value.map((item) => fillValue(item, values));
  }
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([name, item]) => [name, fillValue(item, values)]));
  }
  return value;
}

/** The administration interface of the candidate, as the pinned file writes it. */
export class Administration {
  constructor(repository, candidate, ca) {
    this.pin = pin(repository, candidate);
    this.ca = ca;
    this.key = readFileSync(join(credentialsFolder(candidate), "static-api-key"), "utf8").trim();
  }

  /** Make the call `name` with `values`; the answer, with `values` filled from it. */
  async call(name, values) {
    const call = this.pin.administration.calls[name];
    const headers = { [this.pin.administration.key_header]: this.key, accept: "application/json" };
    let body;
    if (call.body !== undefined) {
      headers["content-type"] = call.content_type || "application/json";
      body = JSON.stringify(fillValue(call.body, values));
    }
    const answer = await exchange({ method: call.method, path: fill(call.path, values), headers, body, ca: this.ca });
    const parsed = json(answer.body);
    for (const [field, placeholder] of Object.entries(call.answer || {})) {
      const target = [...placeholder.matchAll(/\{([a-z_]+)\}/g)].pop();
      const found = field.endsWith("[]")
        ? (parsed?.[field.slice(0, -2)] || []).find((entry) => entry.username === values.username)?.id
        : parsed?.[field];
      if (target && found !== undefined) {
        values[target[1]] = String(found);
      }
    }
    return answer;
  }

  /** The one-time link of the user `values.user_id`. */
  async oneTimeLink(values) {
    await this.call("one_time_link", values);
    return fill(this.pin.administration.calls.one_time_link.link, { ...values, installation: INSTALLATION });
  }
}
