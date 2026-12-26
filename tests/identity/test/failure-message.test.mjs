// The error of a test that waited in vain says what the page was doing, and shows no code and no token (ENG-1.15). It needs
// no provider: the page is invented.

import assert from "node:assert/strict";
import { createServer } from "node:http";
import { Device, launch } from "../lib/browser.mjs";
import { prove } from "../lib/evidence.mjs";

const CODE = "abcdef";
const TOKEN = "Xy12345678901234567890";
const PAGE = `<!doctype html><title>x</title><body>Nothing yet<script>
  fetch("/api/one-time-access-token/${TOKEN}?code=${TOKEN}");
  fetch("/api/never/${TOKEN}");
  fetch("/cut/${TOKEN}").catch(() => undefined);
  console.error("It failed at " + location.origin + "/callback/${TOKEN}?state=${TOKEN} with ${TOKEN} for ${CODE}");
  setTimeout(() => { throw new Error("the page broke"); });
</script>`;

prove("eng_1_15_the_error_of_a_page_says_what_it_was_doing_and_no_code", {}, async (say) => {
  const server = createServer((request, answer) => {
    if (request.url.startsWith("/lc/")) {
      answer.setHeader("content-type", "text/html").end(PAGE);
    } else if (request.url.startsWith("/cut/")) {
      request.socket.destroy();
    } else if (!request.url.startsWith("/api/never/")) {
      answer.writeHead(404).end();
    }
  });
  await new Promise((listening) => server.listen(0, "127.0.0.1", listening));
  const browser = await launch({ leafDigest: "" });
  try {
    const device = await Device.make(browser, { origin: `http://127.0.0.1:${server.address().port}` });
    await device.open(`/lc/${CODE}`);
    assert.equal(await device.advance(["Never there"], async () => false, 2), false);
    const text = await device.explained();
    for (const part of [
      "/lc/(hidden): Nothing yet",
      "GET /api/never/(hidden) for ",
      "GET /api/one-time-access-token/(hidden) 404",
      "GET /cut/(hidden) net::ERR_",
      "It failed at /callback/(hidden) with (hidden) for (hidden)",
      "the page broke",
    ]) {
      assert.ok(text.includes(part), `${part} is not in ${text}`);
    }
    assert.ok(!text.includes(CODE) && !text.includes(TOKEN), "it shows a code or a token");
    // Another page begins without them.
    await device.open("/lc/another");
    assert.ok(!(await device.explained()).includes("another"));
    say(text);
  } finally {
    await browser.close();
    server.closeAllConnections();
    server.close();
  }
});
