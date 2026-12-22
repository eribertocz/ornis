// A plain multicast DNS query for the address record of a host (RFC 6762), sent from its own
// socket and not through the resolver of the system, so that the job sees what another device
// of the network sees (NET-2.1, PRT-4.2).

import { createSocket } from "node:dgram";

export const MDNS_GROUP = "224.0.0.251";
export const MDNS_PORT = 5353;
const TYPE_A = 1;
const CLASS_IN = 1;
/** The top bit of the class of a question asks for a unicast answer (RFC 6762, 5.4). */
const UNICAST_RESPONSE = 0x8000;
/** The top bit of the class of a record flushes the caches (RFC 6762, 10.2). */
const CACHE_FLUSH = 0x8000;

/** The wire form of `name` (such as `office.local`): its labels, then a zero. */
function encodeName(name) {
  const parts = name.split(".").filter(Boolean).map((label) => {
    const bytes = Buffer.from(label, "ascii");
    return Buffer.concat([Buffer.from([bytes.length]), bytes]);
  });
  return Buffer.concat([...parts, Buffer.from([0])]);
}

/** A query with one question: the record A of `host`, asking for a unicast answer. */
export function addressQuery(host) {
  const header = Buffer.alloc(12);
  header.writeUInt16BE(1, 4);
  const tail = Buffer.alloc(4);
  tail.writeUInt16BE(TYPE_A, 0);
  tail.writeUInt16BE(CLASS_IN | UNICAST_RESPONSE, 2);
  return Buffer.concat([header, encodeName(host), tail]);
}

/** The name at `offset` of `message`, with compression, and the offset after it. */
function readName(message, offset) {
  const labels = [];
  let position = offset;
  let end;
  for (let jumps = 0; jumps < 64; jumps += 1) {
    const length = message.readUInt8(position);
    if (length === 0) {
      return { name: labels.join(".").toLowerCase(), next: end ?? position + 1 };
    }
    if ((length & 0xc0) === 0xc0) {
      end ??= position + 2;
      position = message.readUInt16BE(position) & 0x3fff;
    } else {
      labels.push(message.toString("ascii", position + 1, position + 1 + length));
      position += 1 + length;
    }
  }
  throw new Error("A name of the answer loops");
}

/** Every IPv4 address `message` gives for `host` among its records; none when it is not an answer. */
export function addressesOf(message, host) {
  if (message.length < 12 || (message.readUInt16BE(2) & 0x8000) === 0) {
    return [];
  }
  const wanted = host.toLowerCase().replace(/\.$/, "");
  let offset = 12;
  for (let question = 0; question < message.readUInt16BE(4); question += 1) {
    offset = readName(message, offset).next + 4;
  }
  const records = message.readUInt16BE(6) + message.readUInt16BE(8) + message.readUInt16BE(10);
  const found = [];
  for (let record = 0; record < records; record += 1) {
    const { name, next } = readName(message, offset);
    const type = message.readUInt16BE(next);
    const recordClass = message.readUInt16BE(next + 2) & ~CACHE_FLUSH;
    const length = message.readUInt16BE(next + 8);
    const data = next + 10;
    if (name === wanted && type === TYPE_A && recordClass === CLASS_IN && length === 4) {
      found.push([...message.subarray(data, data + 4)].join("."));
    }
    offset = data + length;
  }
  return found;
}

/**
 * Ask the network for `host` from the interface of `address`, once a second, until an answer
 * gives an address or `seconds` pass. The addresses of the first answer, or none.
 */
export function queryAddresses(host, address, seconds = 10) {
  const socket = createSocket({ type: "udp4", reuseAddr: true });
  return new Promise((resolve) => {
    let timer;
    let sender;
    const finish = (addresses) => {
      clearTimeout(timer);
      clearInterval(sender);
      socket.close();
      resolve(addresses);
    };
    socket.on("message", (message) => {
      try {
        const addresses = addressesOf(message, host);
        if (addresses.length > 0) {
          finish(addresses);
        }
      } catch {
        // A message this reader does not understand is not an answer.
      }
    });
    socket.on("error", () => finish([]));
    socket.bind(0, () => {
      socket.setMulticastInterface(address);
      socket.setMulticastLoopback(true);
      const send = () => socket.send(addressQuery(host), MDNS_PORT, MDNS_GROUP);
      send();
      sender = setInterval(send, 1000);
      timer = setTimeout(() => finish([]), seconds * 1000);
    });
  });
}
