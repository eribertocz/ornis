// The plain multicast DNS query of the job (NET-2.1, PRT-4.2).

import assert from "node:assert/strict";
import { test } from "node:test";
import { addressQuery, addressesOf } from "../lib/mdns.mjs";

/** An answer to `addressQuery(host)` with one record A of `host` for `address`, its name compressed. */
function answer(host, address) {
  const query = addressQuery(host);
  const header = Buffer.from(query.subarray(0, 12));
  header.writeUInt16BE(0x8400, 2);
  header.writeUInt16BE(1, 6);
  const record = Buffer.alloc(14);
  record.writeUInt16BE(0xc00c, 0);
  record.writeUInt16BE(1, 2);
  record.writeUInt16BE(0x8001, 4);
  record.writeUInt32BE(120, 6);
  record.writeUInt16BE(4, 10);
  const data = Buffer.from(address.split(".").map(Number));
  return Buffer.concat([header, query.subarray(12), record.subarray(0, 12), data]);
}

test("net_2_1 the query asks for the record A of the host with a unicast answer", () => {
  const query = addressQuery("ornis-ci.local");
  assert.equal(query.readUInt16BE(4), 1);
  assert.deepEqual([...query.subarray(12, 30)], [8, ...Buffer.from("ornis-ci"), 5, ...Buffer.from("local"), 0, 0, 1]);
  assert.equal(query.readUInt16BE(30), 0x8001);
});

test("net_2_1 an answer gives the address of the host, its name compressed", () => {
  assert.deepEqual(addressesOf(answer("ornis-ci.local", "192.168.1.20"), "ornis-ci.local"), ["192.168.1.20"]);
});

test("net_2_1 an answer for another host or a query gives no address", () => {
  assert.deepEqual(addressesOf(answer("other.local", "192.168.1.20"), "ornis-ci.local"), []);
  assert.deepEqual(addressesOf(addressQuery("ornis-ci.local"), "ornis-ci.local"), []);
});
