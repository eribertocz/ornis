// What `start` checks and says around its steps: a port in use (PRT-2.11), the category of the
// network of Windows (PRT-2.12), and a new one-time link in every start (PRT-3.3). Each check gives
// a sentence per problem, and none when all is well.

import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { createServer } from "node:net";
import { dataFolder } from "./candidate.mjs";
import { localAddress } from "./names.mjs";
import { INSTALLATION, WINDOWS, output, programEnvironment } from "./program.mjs";

const HELD_PORT = 443;
const NOTICE = "The network of this computer is not private, so no other device reaches this test. Mark it as private in the network settings of Windows.";

/** The problem of a `start` run while another program held `port`; `left` when it left its data. */
export function portTakenProblem(ran, port, left) {
  const expected = `Port ${port} of this computer is in use. If a test was left running, run ornis-practical-test stop; otherwise close the program that uses it. Then start again.`;
  if (ran.status === 1 && ran.stdout.trim() === expected && !left) {
    return [];
  }
  return [`with port ${port} in use, start exits ${ran.status}${left ? ", leaves its data" : ""} and prints: ${ran.stdout.trim()}`];
}

/**
 * The sockets of 80, 443 and 8443 of this computer with their programs, for the person who reads
 * the job. On Linux also those that do not listen: one that is only bound holds the port too.
 */
export function portHolders() {
  const found = WINDOWS
    ? output("netstat", ["-ano", "-p", "tcp"]).split(/\r?\n/).filter((line) => /:(80|443|8443)\s.*LISTENING/.test(line)).join("\n")
    : output("ss", ["-tanp", "( sport = :80 or sport = :443 or sport = :8443 )"]);
  return `sockets of 80, 443 and 8443:\n${found}`;
}

/** The problem of a computer where another program held `port` before the job did, with `holders`. */
export function heldBeforeProblem(port, error, holders) {
  return `port ${port} was in use before the test started (${error}), so nothing of the program was tested. The job must give it a network where the port is free.\n${holders}`;
}

/** `start` while this process listens on a port, on every address and on the loopback one alone. */
export async function heldPortProblems(program, candidate) {
  const problems = [];
  for (const address of ["0.0.0.0", "127.0.0.1"]) {
    const holder = createServer();
    await new Promise((resolve, reject) => {
      holder.once("error", (error) => reject(new Error(heldBeforeProblem(HELD_PORT, error, portHolders()))));
      holder.listen(HELD_PORT, address, resolve);
    });
    const ran = spawnSync(program, ["start", INSTALLATION, candidate], { env: programEnvironment(), encoding: "utf8", timeout: 60000 });
    await new Promise((resolve) => holder.close(resolve));
    problems.push(...portTakenProblem(ran, HELD_PORT, existsSync(dataFolder())));
  }
  return problems;
}

/** Give the network of the address of `start` the category `category`; the problem when it stays. */
export async function setNetworkCategory(category) {
  const script = `
    $ErrorActionPreference = 'Stop'
    $index = (Get-NetIPAddress -IPAddress '${await localAddress()}' | Select-Object -First 1).InterfaceIndex
    Set-NetConnectionProfile -InterfaceIndex $index -NetworkCategory ${category}
    "$((Get-NetConnectionProfile -InterfaceIndex $index).NetworkCategory)"`;
  const ran = spawnSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8" });
  const found = ran.stdout.trim();
  return found === category ? [] : [`the network is ${found || "not known"}, not ${category}: ${ran.stderr.trim()}`];
}

/**
 * The problems of the texts of a `start` that is ready: its link must be there and not be `before`,
 * that of the start before; the notice of the network must come after the ready line when `notice`
 * says so, and never otherwise. `wait` lets the texts after the ready line arrive.
 */
export async function startTextsProblems(started, { notice, before }, wait = 2000) {
  await new Promise((resolve) => setTimeout(resolve, wait));
  const problems = [];
  if (!started.link || started.link === before) {
    problems.push(started.link ? "start prints the link of the start before" : "start prints no link");
  }
  const after = started.lines.slice(started.lines.findIndex((line) => line.startsWith("Ready.")) + 1);
  const expected = notice ? [NOTICE] : [];
  if (after.join("\n") !== expected.join("\n")) {
    problems.push(`after the ready line start prints: ${after.join(" ") || "nothing"}`);
  }
  return problems;
}
