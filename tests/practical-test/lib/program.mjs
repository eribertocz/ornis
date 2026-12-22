// The program under test: `start` until it prints `practical-test.ready`, and `stop`.

import { spawn, spawnSync } from "node:child_process";

export const INSTALLATION = "ornis-ci";
export const WINDOWS = process.platform === "win32";

/** The environment of the program: English texts (PRT-2.9). */
export function programEnvironment() {
  return { ...process.env, LANG: "C.UTF-8", LC_ALL: "C.UTF-8" };
}

/**
 * Run `start <installation> <candidate>` and wait for its last text. The result holds the lines
 * printed, the one-time link when one was printed, and whether the program is ready or ended.
 */
export function start(program, candidate, seconds = 240) {
  const child = spawn(program, ["start", INSTALLATION, candidate], { env: programEnvironment(), stdio: ["ignore", "pipe", "pipe"] });
  const lines = [];
  let buffer = "";
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ child, lines, ready: false, ended: false }), seconds * 1000);
    const finish = (ready, ended, code) => {
      clearTimeout(timer);
      const link = lines.map((line) => line.match(/^Open this link once, within one hour, to register a passkey for the administrator: (\S+)$/)).find(Boolean);
      resolve({ child, lines, ready, ended, code, link: link ? link[1] : undefined });
    };
    child.stdout.on("data", (chunk) => {
      buffer += chunk.toString("utf8");
      let end;
      while ((end = buffer.indexOf("\n")) >= 0) {
        const line = buffer.slice(0, end).replace(/\r$/, "");
        buffer = buffer.slice(end + 1);
        lines.push(line);
        if (line.startsWith("Ready.")) {
          finish(true, false);
        }
      }
    });
    child.on("exit", (code) => finish(false, true, code));
  });
}

/** Run `stop`, and wait for the `start` it ends. */
export async function stop(program, started) {
  spawnSync(program, ["stop"], { env: programEnvironment(), stdio: "ignore" });
  if (started && started.child.exitCode === null) {
    await new Promise((resolve) => {
      const timer = setTimeout(resolve, 20000);
      started.child.on("exit", () => {
        clearTimeout(timer);
        resolve();
      });
    });
  }
}

/** The standard output of a command, or an empty text when it fails. */
export function output(command, args) {
  const ran = spawnSync(command, args, { encoding: "utf8" });
  return ran.status === 0 ? ran.stdout : "";
}
