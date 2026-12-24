// The ports of the loopback that the tests use. The provider opens one over TCP and one over UDP, so
// a port counts as free only when both are, and several files run at once, so each port is reserved
// by a folder that only one process can make. They are below those that a system gives by itself.

import { createSocket } from "node:dgram";
import { mkdirSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

const FIRST = 20000;
const COUNT = 12000;
const reserved = [];
process.on("exit", () => reserved.forEach((folder) => rmSync(folder, { recursive: true, force: true })));

/** Reserve `port` for this process; whether no other had it. */
function reserve(port) {
  const folder = join(tmpdir(), `ornis-identity-port-${port}`);
  try {
    mkdirSync(folder);
  } catch {
    return false;
  }
  reserved.push(folder);
  return true;
}

/** Whether nobody has `port` over TCP. */
function freeOverTcp(port) {
  return new Promise((resolve) => {
    const server = createServer();
    server.on("error", () => resolve(false));
    server.listen(port, "127.0.0.1", () => server.close(() => resolve(true)));
  });
}

/** Whether nobody has `port` over UDP. */
function freeOverUdp(port) {
  return new Promise((resolve) => {
    const socket = createSocket("udp4");
    socket.on("error", () => {
      socket.close();
      resolve(false);
    });
    socket.bind(port, "127.0.0.1", () => socket.close(() => resolve(true)));
  });
}

/** A port that nobody uses over TCP nor UDP, and that no other test takes until this process ends. */
export async function freePort() {
  for (let tried = 0; tried < 200; tried += 1) {
    const port = FIRST + Math.floor(Math.random() * COUNT);
    if (reserve(port) && (await freeOverTcp(port)) && (await freeOverUdp(port))) {
      return port;
    }
  }
  throw new Error("no free port was found in 200 tries");
}
