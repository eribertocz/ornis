// The CI job of the practical test (PRT-5.1) for one candidate on this platform.
// Usage: node run.mjs <repository> <program> <candidate> <platform> <output>
// It runs with administrator rights, as the program needs them (PRT-2.6).

import { spawnSync } from "node:child_process";
import { createSocket } from "node:dgram";
import { writeFileSync } from "node:fs";
import { hostname } from "node:os";
import { basename, join } from "node:path";
import { Administration, CLIENT_HOST, pin } from "./lib/candidate.mjs";
import { launch, signInOnTestClient, trustRoot } from "./lib/browser.mjs";
import * as items from "./lib/items.mjs";
import { p4 } from "./lib/leaves.mjs";
import { discovery } from "./lib/oidc.mjs";
import { INSTALLATION, output, start, stop } from "./lib/program.mjs";
import { notTried, resultsText, row } from "./lib/results.mjs";
import { accountOf, candidateProcess, isAdministratorAccount, largestMemory, runCommand, saveAndRestore, stopService } from "./lib/system.mjs";

const [repository, program, candidate, platform, outputFile] = process.argv.slice(2);
if (!outputFile) {
  process.stderr.write("usage: node run.mjs <repository> <program> <candidate> <platform> <output>\n");
  process.exit(2);
}

/** The root certificate, as the root pages serve it. */
async function rootPem() {
  const answer = await new Promise((resolve) => {
    import("node:http").then(({ get }) => {
      get({ host: "127.0.0.1", port: 80, path: "/root", headers: { host: CLIENT_HOST } }, (response) => {
        const chunks = [];
        response.on("data", (chunk) => chunks.push(chunk));
        response.on("end", () => resolve(Buffer.concat(chunks)));
      }).on("error", () => resolve(Buffer.alloc(0)));
    });
  });
  const base64 = answer.toString("base64").replace(/(.{64})/g, "$1\n");
  return `-----BEGIN CERTIFICATE-----\n${base64}\n-----END CERTIFICATE-----\n`;
}

/**
 * The address of this computer on the local network, chosen as the program chooses it: the IPv4
 * address of its default route. A UDP socket only chooses its route when connected: no packet
 * is sent.
 */
async function localAddress() {
  const socket = createSocket("udp4");
  await new Promise((resolve, reject) => {
    socket.once("error", reject);
    socket.connect(9, "192.0.2.1", resolve);
  });
  const { address } = socket.address();
  socket.close();
  return address;
}

/**
 * Whether each name of the test answers the address `start` uses to a plain multicast DNS
 * query from another process (NET-2.1, PRT-4.2): what another device of the network sees.
 */
async function namesAnswer() {
  const address = await localAddress();
  let answered = true;
  for (const host of [`${INSTALLATION}.local`, `${INSTALLATION}-id.local`]) {
    const query = spawnSync(process.execPath, [join(repository, "tests/practical-test/mdns-query.mjs"), host, address], { encoding: "utf8" });
    process.stderr.write(`names: ${query.stdout.trim() || query.stderr.trim()}\n`);
    answered &&= query.status === 0;
  }
  if (!answered) {
    diagnoseNames(address);
  }
  return answered;
}

/**
 * What the job log shows of names that do not answer, for the person who reads the job: whether
 * this computer's own name answers the same query, and what the system resolver gives.
 */
function diagnoseNames(address) {
  const own = `${hostname().toLowerCase()}.local`;
  const query = spawnSync(process.execPath, [join(repository, "tests/practical-test/mdns-query.mjs"), own, address], { encoding: "utf8" });
  process.stderr.write(`names: the computer's own name: ${query.stdout.trim() || query.stderr.trim()}\n`);
  if (process.platform === "win32") {
    for (const host of [`${INSTALLATION}.local`, own]) {
      const script = `Resolve-DnsName -Name '${host}' -Type A -ErrorAction Continue 2>&1 | Out-String`;
      process.stderr.write(`names: Resolve-DnsName ${host}:\n${output("powershell", ["-NoProfile", "-Command", script])}\n`);
    }
  }
}

/** Record the result of `item` from `check`; a check that throws is red. */
async function record(rows, item, check) {
  try {
    const [result, note] = await check();
    rows.push(row(candidate, platform, item, result, note));
  } catch (error) {
    rows.push(row(candidate, platform, item, "red", `The check failed: ${String(error).split("\n")[0]}`));
  }
}

/** M5, M7 and M9, which stop and start the candidate, after every other item. */
async function serviceItems(t, rows) {
  const programName = basename(pin(repository, candidate).files.find((file) => file.platform === platform).url);
  let process = candidateProcess(candidate);
  const memory = process ? largestMemory(candidate, process) : undefined;
  await record(rows, "M9", () => ["green", memory === undefined ? "" : `${Math.round(memory)} MiB`]);
  await record(rows, "M5", async () => {
    await stop(program, t.started);
    const failed = saveAndRestore(repository, candidate, programName);
    t.started = await start(program, candidate);
    if (failed || !t.started.ready) {
      return ["red", failed || "The candidate did not start again after the restore"];
    }
    const again = await signInOnTestClient(t.admin);
    return again?.sub && again.sub === t.first?.sub ? ["green", ""] : ["red", "The subject of admin changed after the restore"];
  });
  process = candidateProcess(candidate);
  await record(rows, "M7", () => {
    if (!process) {
      return ["red", "The candidate's process was not found"];
    }
    const account = accountOf(process);
    if (isAdministratorAccount(account, process)) {
      return ["red", `The candidate runs as the administrator account ${account}`];
    }
    const seconds = stopService(candidate);
    return seconds !== undefined && seconds <= 10 ? ["green", ""] : ["red", "The service did not stop within 10 seconds"];
  });
}

/** Every item, in an order where each finds what the one before left. */
async function checkItems(t, rows) {
  await record(rows, "M1", () => items.m1(t));
  await record(rows, "M2", () => items.m2(t));
  await record(rows, "M3", () => items.m3(t));
  await record(rows, "M13", () => items.m13(t));
  await record(rows, "M19", () => items.m19(t));
  await record(rows, "M4", () => items.m4(t));
  await record(rows, "M15", () => items.m15(t));
  await record(rows, "M10", () => items.m10(t));
  const [m11, m8] = await items.m11AndM8(t).catch((error) => [["red", String(error)], ["red", String(error)]]);
  rows.push(row(candidate, platform, "M11", ...m11), row(candidate, platform, "M8", ...m8));
  await record(rows, "M12", () => items.m12(t));
  await record(rows, "M17", () => items.m17(t));
  await record(rows, "M16", () => items.m16(t));
  await record(rows, "P4", () => p4(t));
  await serviceItems(t, rows);
}

/** What the job log shows of a candidate that did not start, for the person who reads the job. */
function diagnose() {
  if (process.platform === "win32") {
    const listening = output("netstat", ["-ano", "-p", "tcp"]).split(/\r?\n/).filter((line) => /:(80|443|8443)\s.*LISTENING/.test(line));
    process.stderr.write(`listening on 80, 443 and 8443:\n${listening.join("\n")}\n`);
  } else {
    const unit = `ornis-practical-test-${candidate}.service`;
    process.stderr.write(output("journalctl", ["-u", unit, "--no-pager", "-n", "40"]));
    process.stderr.write(output("systemctl", ["status", unit, "--no-pager"]));
    process.stderr.write(output("journalctl", ["-n", "20", "--no-pager"]));
    const file = pin(repository, candidate).files.find((entry) => entry.platform === platform);
    if (file) {
      process.stderr.write("a command unit with the properties of the service:\n");
      runCommand(repository, candidate, basename(file.url), ["--help"], "inherit");
    }
  }
}

async function main() {
  const t = { repository, candidate };
  t.started = await start(program, candidate);
  for (const line of t.started.lines) {
    process.stderr.write(`program: ${line.includes("/lc/") ? "(the one-time link)" : line}\n`);
  }
  if (!t.started.ready) {
    diagnose();
    const reason = t.started.lines.at(-2) || t.started.lines.at(-1) || "The program did not start";
    await stop(program, t.started);
    writeFileSync(outputFile, resultsText(notTried(candidate, platform, reason)));
    return;
  }
  t.link = t.started.link;
  if (!(await namesAnswer())) {
    process.exitCode = 1;
  }
  const rows = [];
  try {
    const pem = await rootPem();
    t.ca = pem;
    trustRoot(pem);
    t.browser = await launch();
    t.document = (await discovery(pem)).document;
    t.administration = new Administration(repository, candidate, pem);
    await checkItems(t, rows);
  } finally {
    await t.browser?.close().catch(() => undefined);
    await stop(program, t.started);
    writeFileSync(outputFile, resultsText(rows));
  }
}


await main();
