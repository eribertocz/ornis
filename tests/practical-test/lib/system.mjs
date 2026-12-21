// What the job reads of the candidate's service on the system (M5, M7, M9): its process and
// account, its largest memory, its stop, and its own export and import commands run as PRT-2.7
// states.

import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { credentialsFolder, dataFolder, fill, pin } from "./candidate.mjs";
import { INSTALLATION, WINDOWS, output } from "./program.mjs";

/** The service of the candidate (PRT-2.7). */
export function serviceName(candidate) {
  return `ornis-practical-test-${candidate}`;
}

/** The process of the candidate, or `undefined`. */
export function candidateProcess(candidate) {
  if (WINDOWS) {
    const script = `$service = Get-CimInstance Win32_Service -Filter "Name='${serviceName(candidate)}'"; (Get-CimInstance Win32_Process -Filter "ParentProcessId=$($service.ProcessId)" | Select-Object -First 1).ProcessId`;
    const found = output("powershell", ["-NoProfile", "-Command", script]).trim();
    return found ? Number(found) : undefined;
  }
  const found = output("systemctl", ["show", "-p", "MainPID", "--value", `${serviceName(candidate)}.service`]).trim();
  return found && found !== "0" ? Number(found) : undefined;
}

/** The account of the process `process`, as the system names it. */
export function accountOf(process) {
  if (WINDOWS) {
    return output("powershell", ["-NoProfile", "-Command", `(Get-Process -Id ${process} -IncludeUserName).UserName`]).trim();
  }
  return output("ps", ["-o", "user=", "-p", String(process)]).trim();
}

/** Whether the account `account` of the process `process` is an administrator of the system. */
export function isAdministratorAccount(account, process) {
  if (WINDOWS) {
    const members = output("powershell", ["-NoProfile", "-Command", "(Get-LocalGroupMember -SID S-1-5-32-544).Name"])
      .split(/\r?\n/)
      .map((name) => name.trim().toLowerCase());
    return /^nt authority\\system$/i.test(account) || members.includes(account.toLowerCase());
  }
  const uid = output("ps", ["-o", "uid=", "-p", String(process)]).trim();
  return uid === "0" || account === "root";
}

/** The largest memory of the candidate's process so far, in MiB, or `undefined`. */
export function largestMemory(candidate, process) {
  if (WINDOWS) {
    const bytes = output("powershell", ["-NoProfile", "-Command", `(Get-Process -Id ${process}).PeakWorkingSet64`]).trim();
    return bytes ? Number(bytes) / 1048576 : undefined;
  }
  const peak = output("systemctl", ["show", "-p", "MemoryPeak", "--value", `${serviceName(candidate)}.service`]).trim();
  if (/^\d+$/.test(peak)) {
    return Number(peak) / 1048576;
  }
  const status = output("cat", [`/proc/${process}/status`]);
  const found = status.match(/^VmHWM:\s+(\d+) kB$/m);
  return found ? Number(found[1]) / 1024 : undefined;
}

/** Stop the candidate's service; the seconds it took, or `undefined` when it did not stop. */
export function stopService(candidate) {
  const begun = Date.now();
  const stopped = WINDOWS
    ? spawnSync("powershell", ["-NoProfile", "-Command", `Stop-Service -Name '${serviceName(candidate)}' -ErrorAction Stop`], { stdio: "ignore" }).status === 0
    : spawnSync("systemctl", ["stop", `${serviceName(candidate)}.service`], { stdio: "ignore" }).status === 0;
  return stopped ? (Date.now() - begun) / 1000 : undefined;
}

/** The state folder of the candidate (PRT-2.7). */
export function stateFolder(candidate) {
  return WINDOWS ? join(dataFolder(), candidate, "state") : `/var/lib/${serviceName(candidate)}`;
}

/** The settings of the candidate for a command, every placeholder filled (PRT-3.2). */
function settings(repository, candidate, credentials) {
  const values = { installation: INSTALLATION, state: stateFolder(candidate), credentials };
  return Object.fromEntries(Object.entries(pin(repository, candidate).environment).map(([name, value]) => [name, fill(value, values)]));
}

/** Run one of the candidate's own commands with its service stopped (PRT-2.7); whether it passed. */
export function runCommand(repository, candidate, programName, args, errors = "ignore") {
  if (WINDOWS) {
    const program = join(dataFolder(), candidate, programName);
    const environment = { ...process.env, ...settings(repository, candidate, credentialsFolder(candidate)) };
    return spawnSync(program, args, { env: environment, stdio: "ignore" }).status === 0;
  }
  const unit = `${serviceName(candidate)}-command`;
  const files = credentialsFolder(candidate);
  const run = `/run/${serviceName(candidate)}/${programName}`;
  const properties = [
    "DynamicUser=yes",
    `StateDirectory=${serviceName(candidate)}`,
    "NoNewPrivileges=yes",
    "ProtectSystem=strict",
    "ProtectHome=yes",
    "PrivateTmp=yes",
    `BindReadOnlyPaths=${join(files, programName)}:${run}`,
    ...["leaf.pem", "leaf-key.pem", "encryption-key", "static-api-key"].map((name) => `LoadCredential=${name}:${join(files, name)}`),
  ];
  mkdirSync(dirname(run), { recursive: true });
  writeFileSync(run, "", { mode: 0o755 });
  const environment = Object.entries(settings(repository, candidate, `/run/credentials/${unit}.service`)).map(([name, value]) => `--setenv=${name}=${value}`);
  const command = ["--wait", "--pipe", "--quiet", "--collect", `--unit=${unit}`, ...properties.map((property) => `--property=${property}`), ...environment, run, ...args];
  return spawnSync("systemd-run", command, { stdio: ["ignore", "ignore", errors] }).status === 0;
}

/** Save the state with the export command, empty the state, and restore it with the import command. */
export function saveAndRestore(repository, candidate, programName) {
  const entry = pin(repository, candidate);
  const name = "ornis-practical-test-export.zip";
  const file = join(stateFolder(candidate), name);
  const kept = join(dataFolder(), name);
  if (!runCommand(repository, candidate, programName, entry.export_command.map((word) => fill(word, { file })))) {
    return "The export command failed";
  }
  copyFileSync(file, kept);
  for (const found of readdirSync(stateFolder(candidate))) {
    rmSync(join(stateFolder(candidate), found), { recursive: true, force: true });
  }
  copyFileSync(kept, file);
  rmSync(kept, { force: true });
  if (!runCommand(repository, candidate, programName, entry.import_command.map((word) => fill(word, { file })))) {
    return "The import command failed";
  }
  rmSync(file, { force: true });
  return undefined;
}
