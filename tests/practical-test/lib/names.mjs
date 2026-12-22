// Whether the names of the test answer as the devices need them (NET-2.1, PRT-4.2, P5). Each check
// gives a sentence per problem, and none when all is well.

import { spawnSync } from "node:child_process";
import { createSocket } from "node:dgram";
import { hostname, networkInterfaces } from "node:os";
import { join } from "node:path";
import { INSTALLATION, WINDOWS, output } from "./program.mjs";

export const NAMES = [`${INSTALLATION}.local`, `${INSTALLATION}-id.local`];
/** How long a query waits for an answer that must come, and for one that must not. */
const ANSWER_SECONDS = 10;
const SILENCE_SECONDS = 3;

/** The problem of a name that must give `address` and no other. */
export function onlyAddressProblem(source, host, addresses, address) {
  if (addresses.length === 1 && addresses[0] === address) {
    return [];
  }
  return [`${source}: ${host} gives ${addresses.join(", ") || "no address"}, not only ${address}`];
}

/** The problem of a name asked on another adapter: it may stay silent, but gives no other address. */
export function otherAdapterProblem(adapter, host, addresses, address) {
  const others = addresses.filter((found) => found !== address);
  return others.length === 0 ? [] : [`adapter ${adapter}: ${host} gives ${others.join(", ")}, not the address of start`];
}

/**
 * The address of this computer on the local network, chosen as the program chooses it: the IPv4
 * address of its default route. A UDP socket only chooses its route when connected: no packet
 * is sent.
 */
export async function localAddress() {
  const socket = createSocket("udp4");
  await new Promise((resolve, reject) => {
    socket.once("error", reject);
    socket.connect(9, "192.0.2.1", resolve);
  });
  const { address } = socket.address();
  socket.close();
  return address;
}

/** The IPv4 addresses of the other adapters of this computer. */
function otherAddresses(address) {
  return Object.values(networkInterfaces())
    .flat()
    .filter((found) => found.family === "IPv4" && !found.internal && found.address !== address)
    .map((found) => found.address);
}

/** The addresses `host` gives to a plain multicast DNS query of another process. */
function ask(repository, host, from, seconds, ...how) {
  const script = join(repository, "tests/practical-test/mdns-query.mjs");
  const query = spawnSync(process.execPath, [script, host, from, String(seconds), ...how], { encoding: "utf8" });
  if (query.status !== 0) {
    throw new Error(`the query for ${host} from ${from} failed: ${query.stderr.trim()}`);
  }
  const addresses = JSON.parse(query.stdout);
  process.stderr.write(`names: ${host} asked from ${[from, ...how].join(", ")}: ${addresses.join(", ") || "no answer"}\n`);
  return addresses;
}

/** The addresses the resolver of Windows gives for `host`, as a browser of this computer asks. */
function resolveOnWindows(host) {
  const script = `Clear-DnsClientCache; (Resolve-DnsName -Name '${host}' -Type A -ErrorAction SilentlyContinue).IPAddress`;
  const addresses = output("powershell", ["-NoProfile", "-Command", script]).split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
  process.stderr.write(`names: Resolve-DnsName ${host}: ${addresses.join(", ") || "no answer"}\n`);
  return addresses;
}

/**
 * The computer's own name, which the DNS client of Windows answers on every adapter (P5). It is
 * also the control of the query: when it has no answer either, the runner is at fault. Asked from a
 * socket only bound to each adapter, it shows that the question of `start` leaves through the
 * interface of its address, whichever adapter Windows prefers (PRT-4.4).
 */
function ownNameProblems(repository, from) {
  const own = `${hostname().toLowerCase()}.local`;
  return [[], ["bound"]].flatMap((how) => {
    const addresses = ask(repository, own, from, ANSWER_SECONDS, ...how);
    return addresses.includes(from) ? [] : [`the computer's own name ${own} gives ${addresses.join(", ") || "no address"}, not ${from}`];
  });
}

/**
 * Every problem of the names now. `additional` is the address of the adapter the job added, so
 * that the computer has several: without it the check of the other adapters is itself a problem.
 */
export async function namesProblems(repository, additional) {
  const address = await localAddress();
  const others = otherAddresses(address);
  const problems = others.includes(additional) ? [] : [`the additional adapter ${additional || "of the job"} is missing`];
  for (const host of NAMES) {
    problems.push(...onlyAddressProblem("multicast DNS", host, ask(repository, host, address, ANSWER_SECONDS), address));
    if (WINDOWS) {
      problems.push(...onlyAddressProblem("Resolve-DnsName", host, resolveOnWindows(host), address));
    }
    for (const other of others) {
      problems.push(...otherAdapterProblem(other, host, ask(repository, host, other, SILENCE_SECONDS), address));
    }
  }
  if (WINDOWS) {
    problems.push(...ownNameProblems(repository, address), ...ownNameProblems(repository, additional));
  }
  return problems;
}
