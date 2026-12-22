// The CI job of the practical test (PRT-5.1) for one candidate on this platform.
// Usage: node run.mjs <repository> <program> <candidate> <platform> <output> <additional address>
// The additional address is that of the adapter the job added to the computer (NET-2.1).
// It runs with administrator rights, as the program needs them (PRT-2.6).

import { writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { Administration, CLIENT_HOST, dataFolder, pin } from "./lib/candidate.mjs";
import { launch, signInOnTestClient, trustRoot } from "./lib/browser.mjs";
import { expectedRules, rulesProblem, systemRules } from "./lib/firewall.mjs";
import * as items from "./lib/items.mjs";
import { heldPortProblems, setNetworkCategory, startTextsProblems } from "./lib/starts.mjs";
import { p4 } from "./lib/leaves.mjs";
import { namesProblems } from "./lib/names.mjs";
import { discovery } from "./lib/oidc.mjs";
import { WINDOWS, output, start, stop } from "./lib/program.mjs";
import { notStartedProblem, notTried, resultsText, row } from "./lib/results.mjs";
import { accountOf, candidateProcess, isAdministratorAccount, largestMemory, runCommand, saveAndRestore, stopService } from "./lib/system.mjs";

const [repository, program, candidate, platform, outputFile, additionalAddress] = process.argv.slice(2);
if (!additionalAddress) {
  process.stderr.write("usage: node run.mjs <repository> <program> <candidate> <platform> <output> <additional address>\n");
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

/** Fail the job for each problem of `check`, or when the check itself fails; the results stay. */
async function enforce(moment, check) {
  const problems = await Promise.resolve().then(check).catch((error) => [String(error)]);
  for (const problem of problems) {
    process.stderr.write(`FAILED ${moment}: ${problem}\n`);
    process.exitCode = 1;
  }
  if (problems.length === 0) {
    process.stderr.write(`passed ${moment}\n`);
  }
}

/** The names answer, whatever `moment` of the run it is (NET-2.1, PRT-4.2). */
function requireNames(moment) {
  return enforce(`the names, ${moment}`, () => namesProblems(repository, additionalAddress));
}

/** The firewall of Windows has exactly the rules `expected` (PRT-2.10). */
async function requireRules(moment, expected) {
  if (WINDOWS) {
    await enforce(`the firewall, ${moment}`, () => rulesProblem(systemRules(), expected));
  }
}

/** The network of the address of `start` is of `category`, on Windows (PRT-2.12). */
async function requireCategory(category) {
  if (WINDOWS) {
    await enforce(`the network made ${category}`, () => setNetworkCategory(category));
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
    await requireCategory("Private");
    const link = t.started.link;
    t.started = await start(program, candidate);
    await enforce("the texts of the second start", () => startTextsProblems(t.started, { notice: false, before: link }));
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
  await requireNames("before the candidate stops for the first time");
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
  await enforce("a port in use", () => heldPortProblems(program, candidate));
  await requireCategory("Public");
  t.started = await start(program, candidate);
  for (const line of t.started.lines) {
    process.stderr.write(`program: ${line.includes("/lc/") ? "(the one-time link)" : line}\n`);
  }
  if (!t.started.ready) {
    diagnose();
    const file = pin(repository, candidate).files.find((entry) => entry.platform === platform);
    await enforce("the end of start", () => notStartedProblem(file, t.started));
    const reason = t.started.lines.at(-2) || t.started.lines.at(-1) || "The program did not start";
    await stop(program, t.started);
    await requireRules("after stop", []);
    writeFileSync(outputFile, resultsText(notTried(candidate, platform, reason)));
    return;
  }
  t.link = t.started.link;
  await enforce("the texts of the first start", () => startTextsProblems(t.started, { notice: WINDOWS }));
  await requireNames("once start is ready");
  const candidateProgram = join(dataFolder(), candidate, basename(pin(repository, candidate).files.find((file) => file.platform === platform).url));
  await requireRules("once start is ready", expectedRules(candidate, candidateProgram, resolve(program)));
  const rows = [];
  try {
    const pem = await rootPem();
    t.ca = pem;
    trustRoot(pem);
    t.browser = await launch();
    t.document = (await discovery(pem)).document;
    t.administration = new Administration(repository, candidate, pem);
    await checkItems(t, rows);
    await requireNames("at the end, before stop");
  } finally {
    await t.browser?.close().catch(() => undefined);
    await stop(program, t.started);
    await requireRules("after stop", []);
    writeFileSync(outputFile, resultsText(rows));
  }
}


await main();
