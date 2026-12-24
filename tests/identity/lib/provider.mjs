// The real provider, started by the test on the loopback with the settings of IDP-4.7 and a state
// of its own that `remove` deletes.

import { spawn, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PROVIDER_HOST, makeAuthority } from "./authority.mjs";
import { pause, secret } from "./evidence.mjs";
import { exchange } from "./exchange.mjs";
import { freePort } from "./ports.mjs";
import { WINDOWS, program } from "./program.mjs";

/** The settings of IDP-4.7 that do not depend on the installation. */
export const SETTINGS = {
  UI_CONFIG_DISABLED: "true",
  ALLOW_USER_SIGNUPS: "disabled",
  EMAIL_LOGIN_CODES: "disabled",
  EMAIL_LOGIN_CODES_FOR_ADMINS: "false",
  DEVICE_LOGIN_ENABLED: "false",
  SMTP_ENABLED: "false",
  REQUIRE_USER_EMAIL: "false",
  EMAILS_VERIFIED: "false",
  ALLOW_OWN_ACCOUNT_EDIT: "false",
  LDAP_ENABLED: "false",
  CIMD_URL_ALLOWLIST: "[]",
  ENABLED_FEATURES: "[]",
  WEBAUTHN_USER_VERIFICATION: "required",
  SESSION_DURATION: "1440",
  ANALYTICS_DISABLED: "true",
  VERSION_CHECK_DISABLED: "true",
  FIDO_MDS_URL: "disabled",
  FIDO_CMDS_URL: "disabled",
  ICON_LIBRARY_URL: "disabled",
  OUTBOUND_ALLOWED_HOSTS_CLIENT_LOGO: "none",
  OUTBOUND_ALLOWED_HOSTS_CLIENT_METADATA: "none",
  OUTBOUND_ALLOWED_HOSTS_SCIM: "none",
  OUTBOUND_ALLOWED_HOSTS_FEDERATED_JWKS: "none",
  OUTBOUND_ALLOWED_HOSTS_LDAP_PICTURE: "none",
  OUTBOUND_ALLOWED_HOSTS_APPLICATION_IMAGE: "none",
  OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT: "localhost",
  ALLOW_INSECURE_CALLBACK_URLS: "false",
  DISABLE_RATE_LIMITING: "false",
  TRUST_PROXY: "false",
  APP_NAME: "Ornis",
};

const running = new Set();
process.on("exit", () => running.forEach((child) => child.kill("SIGKILL")));

export class Provider {
  /** A provider with an empty state, not started. */
  static async make(settings = {}) {
    const provider = new Provider();
    provider.program = await program();
    provider.folder = mkdtempSync(join(tmpdir(), "ornis-identity-"));
    provider.state = join(provider.folder, "state");
    mkdirSync(provider.state);
    provider.authority = makeAuthority(provider.folder);
    provider.port = await freePort();
    provider.ownPort = await freePort();
    provider.origin = `https://${PROVIDER_HOST}:${provider.port}`;
    provider.administrationKey = secret(randomBytes(32).toString("base64url"));
    writeFileSync(join(provider.folder, "administration-key"), provider.administrationKey, { mode: 0o600 });
    writeFileSync(join(provider.folder, "encryption-key"), secret(randomBytes(32).toString("base64url")), { mode: 0o600 });
    provider.settings = settings;
    provider.log = "";
    return provider;
  }

  #environment(preparation) {
    const system = Object.fromEntries(["PATH", "SystemRoot", "TEMP", "TMP", "TMPDIR"].filter((name) => process.env[name]).map((name) => [name, process.env[name]]));
    return {
      ...system,
      ...SETTINGS,
      ...this.settings,
      APP_URL: this.origin,
      HOST: "127.0.0.1",
      PORT: String(this.port),
      // The port over UDP that the program opens for itself, 1414 unless it is said.
      CLUSTER_PORT: String(this.ownPort),
      DB_CONNECTION_STRING: join(this.state, "data"),
      UPLOAD_PATH: join(this.state, "uploads"),
      CACHE_PATH: join(this.state, "cache"),
      ENCRYPTION_KEY_FILE: join(this.folder, "encryption-key"),
      TLS_CERT_FILE: this.authority.leafFile,
      TLS_KEY_FILE: this.authority.keyFile,
      SSL_CERT_FILE: this.authority.rootFile,
      ...(preparation ? { STATIC_API_KEY_FILE: join(this.folder, "administration-key") } : {}),
    };
  }

  /**
   * Start the program, with the administration key only in a preparation (IDP-4.4), and wait until
   * it answers. After an end without a stop the program refuses to start while the mark of the one
   * before is fresh: it is started again until it does. Gives the seconds that all of it took, by a clock that a
   * change of the clock of the computer does not move.
   */
  async start({ preparation = false, seconds = 120 } = {}) {
    const begun = performance.now();
    const mark = this.log.length;
    this.refusedStarts = 0;
    for (;;) {
      this.launch({ preparation });
      if (await this.answers()) {
        return (performance.now() - begun) / 1000;
      }
      if (!this.log.slice(mark).includes("already one instance") || performance.now() - begun > seconds * 1000) {
        throw new Error(`the provider did not start: ${this.log.slice(-1500)}`);
      }
      this.refusedStarts += 1;
      await pause(1000);
    }
  }

  /** Start the program without waiting. */
  launch({ preparation = false } = {}) {
    const child = spawn(this.program, [], { cwd: this.folder, env: this.#environment(preparation), stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
    running.add(child);
    this.child = child;
    this.endedByTest = false;
    this.ended = new Promise((resolve) => child.on("exit", () => resolve(running.delete(child))));
    for (const stream of [child.stdout, child.stderr]) {
      stream.on("data", (chunk) => {
        this.log += chunk;
      });
    }
  }

  /** Wait until the program answers; whether it did before it ended. */
  async answers() {
    while (this.child.exitCode === null && this.child.signalCode === null) {
      if ((await this.call("GET", "/healthz")).status === 204) {
        return true;
      }
      await pause(50);
    }
    return false;
  }

  /** Run one of the program's own commands with its service stopped; its status and what it says. */
  command(...words) {
    const run = spawnSync(this.program, words, { cwd: this.folder, env: this.#environment(false), encoding: "utf8", timeout: 60000, windowsHide: true });
    return { status: run.status, said: `${run.stdout}${run.stderr}` };
  }

  /**
   * Take the data to a new, empty folder with the program's own `export` and `import`, as a restore
   * does; what each one answered. The next start uses the new folder, and the old one stays as it was.
   */
  restoreToNewFolder() {
    const file = join(this.folder, `export-${randomBytes(4).toString("hex")}.zip`);
    const saved = this.command("export", "--path", file);
    this.state = mkdtempSync(join(this.folder, "restored-"));
    const restored = this.command("import", "--path", file, "--yes");
    rmSync(file, { force: true });
    return [saved, restored];
  }

  /** Stop the program as a service manager does; on Windows there is only its end. */
  async stop() {
    this.endedByTest = true;
    this.child?.kill(WINDOWS ? "SIGKILL" : "SIGTERM");
    await this.ended;
  }

  /** End the program at once, as a power cut does. */
  async kill() {
    this.endedByTest = true;
    this.child?.kill("SIGKILL");
    await this.ended;
  }

  /** Stop the program and delete everything that this provider left on the computer. */
  async remove() {
    await this.kill();
    this.authority.forget();
    rmSync(this.folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
  }

  /** The answer `made`; when the program has ended and no test ended it, an error that says why it did. */
  async #alive(made) {
    const answer = await made;
    if (answer.status === 0 && !this.endedByTest && (await Promise.race([this.ended.then(() => true), pause(15000)]))) {
      const reason = /ERR Failed to run .*/.exec(this.log) ?? /ERR .*/.exec(this.log);
      throw new Error(`the provider ended by itself (${answer.text}): ${reason?.[0] ?? "nothing in its log"}`);
    }
    return answer;
  }

  /** One request to the provider; `body` is sent as JSON. */
  call(method, path, { headers = {}, body, from } = {}) {
    const type = body === undefined ? {} : { "content-type": method === "PATCH" ? "application/merge-patch+json" : "application/json" };
    const sent = body === undefined ? undefined : JSON.stringify(body);
    return exchange({ host: PROVIDER_HOST, port: this.port, ca: this.authority.root, method, path, headers: { ...type, ...headers }, body: sent, from });
  }

  /** Post the form `fields` to `path`. */
  form(path, fields, { headers = {}, from } = {}) {
    const body = new URLSearchParams(fields).toString();
    return exchange({ host: PROVIDER_HOST, port: this.port, ca: this.authority.root, method: "POST", path, headers: { "content-type": "application/x-www-form-urlencoded", ...headers }, body, from });
  }

  /** One request with the administration key of a preparation. */
  prepare(method, path, body) {
    return this.#alive(this.call(method, path, { body, headers: { "x-api-key": this.administrationKey } }));
  }
}
