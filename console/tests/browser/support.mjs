// What the tests in the browsers share: a page with an invented server behind it, which watches that
// nothing is refused by the content security policy, nothing fails and nothing comes from elsewhere.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test as base, expect } from "@playwright/test";
import { read, readFromRepository } from "../../scripts/files.mjs";
import { merge, parseCatalog } from "../../scripts/generate/texts.mjs";
import { InventedServer } from "../server/invented.mjs";
import { MOVING, STORIES, tell } from "../server/story.mjs";

export { expect, InventedServer };

export const THEMES = {
  light: { colorScheme: "light", contrast: "no-preference" },
  dark: { colorScheme: "dark", contrast: "no-preference" },
  "high-contrast-light": { colorScheme: "light", contrast: "more" },
  "high-contrast-dark": { colorScheme: "dark", contrast: "more" },
};
export const WIDTHS = [320, 768, 1280];
export const NAMES = [...Object.keys(STORIES), ...Object.keys(MOVING)];

const AXE = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const own = (code) => merge(JSON.parse(read(`catalog/${code}.json`)), parseCatalog(readFromRepository(`crates/ornis-catalog/catalog/${code}.toml`)));
const TEXTS = { en: own("en"), es: own("es") };

/** A text of the catalog, with its simple placeholders. */
export const say = (key, values = {}, language = "es") =>
  TEXTS[language][key] && whole(TEXTS[language][key].replaceAll(/<\/?b>/g, "").replaceAll(/\{([a-z_]+)\}/g, (_, name) => values[name] ?? name));

/** A date as the console writes it: no line ends after its hyphens. */
export const whole = (text) => text.replaceAll(/\b(\d{4})-(\d{2})-(\d{2})\b/g, "$1-\u2060$2-\u2060$3");

/**
 * WebKit says so of a request that was on its way when the test went to another page, and of one whose connection the test cut. An
 * error of the console has other words.
 */
export const isOfALostRequest = (error) => /(?:EventSource|Fetch API) cannot load \S.* due to access control checks/.test(String(error));

/** Everything that the browser complains about. A lost connection is part of the tests. */
function watchPage(page) {
  const complaints = [];
  page.on("pageerror", (error) => {
    if (!isOfALostRequest(error)) complaints.push(`error: ${error}`);
  });
  page.on("console", (message) => {
    const text = message.text();
    const isLost = /Failed to load resource|ERR_|NetworkError|Could not connect|access control checks|can.t establish a connection|connection to .* was interrupted|network connection was lost/i.test(text);
    // NS_BINDING_ABORTED of Firefox: the test went to another page while a typeface was on its way.
    const isLeft = text.includes("downloadable font") && text.includes("status=2152398850");
    if (["error", "warning"].includes(message.type()) && !isLost && !isLeft) complaints.push(`console: ${text}`);
  });
  page.on("request", (request) => {
    const { hostname, protocol } = new URL(request.url());
    if (hostname !== "127.0.0.1" && protocol !== "blob:") complaints.push(`request to ${request.url()}`);
  });
  page.on("dialog", (dialog) => {
    complaints.push(`dialog: ${dialog.message()}`);
    void dialog.dismiss();
  });
  return complaints;
}

export const test = base.extend({
  /** Whether the test provokes the refusals of the content security policy on purpose. */
  refusals: [false, { option: true }],
  /** Opens a state of the sketch, or an address with a server that the test prepared. */
  open: async ({ page, refusals }, use, testInfo) => {
    const servers = [];
    const complaints = watchPage(page);
    const open = async (what, { language = "es", folder } = {}) => {
      const server = typeof what === "string" ? (await tell(what, folder)).server : what.server;
      servers.push(server);
      if (language !== "es") server.change("getSession", (session) => (session.language = language));
      // Before anybody is signed in, the language is that of the browser.
      await page.addInitScript((code) => Object.defineProperty(navigator, "languages", { configurable: true, get: () => [code] }), language);
      const path = typeof what === "string" ? (STORIES[what]?.[0] ?? MOVING[what].path) : what.path;
      await arrive(page, server.address + path);
      if (typeof what === "string" && MOVING[what]) {
        await MOVING[what].then(page, server);
        await page.evaluate(() => document.fonts.ready);
      } else await ready(page);
      return server;
    };
    await use(open);
    if (testInfo.status === "timedOut") console.log(`${testInfo.title}: ${JSON.stringify(servers.map(({ address, heard, sockets }) => ({ address, heard, open: sockets.size })))}`);
    if (!refusals) expect(complaints).toEqual([]);
    expect(servers.flatMap((server) => server.defects)).toEqual([]);
    await page.close();
    for (const server of servers) await server.stop();
  },
});

/**
 * Goes to an address, and waits until the page itself says that it is there and whole. `Cross-Origin-Opener-Policy` makes Firefox
 * move the page to another process, and there its driver sometimes loses the message that the page arrived: `goto`, and every wait
 * of a locator after it, then waits for ever for a page that a person already reads. When `goto` says that it failed, it failed.
 */
async function arrive(page, address) {
  await page.evaluate(() => void (globalThis.isBefore = true));
  const isThere = page.waitForFunction(() => globalThis.isBefore === undefined && document.readyState === "complete");
  await Promise.race([isThere, page.goto(address).then(() => isThere)]);
}

/** Waits until the page has its data and its typeface. It asks the page and no locator, for the reason that `arrive` gives. */
export async function ready(page) {
  await page.waitForFunction(() => document.querySelector("h1")?.checkVisibility({ visibilityProperty: true }) === true);
  await page.waitForFunction(() => document.querySelector(".waiting") === null, null, { timeout: 5_000 });
  await page.evaluate(() => document.fonts.ready);
}

/** Every finding of axe-core for WCAG 2.2 AA and its good practices. */
export async function findings(page) {
  // A color on its way to another is none of the design: what moves ends first. What turns for ever, as a wait, does not count.
  await page.evaluate(() => Promise.allSettled(document.getAnimations().filter((one) => Number.isFinite(one.effect?.getComputedTiming().endTime)).map((one) => one.finished)));
  await page.evaluate(AXE);
  const results = await page.evaluate(() =>
    globalThis.axe.run(document, { resultTypes: ["violations"], runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"] }),
  );
  return results.violations.flatMap(({ id, nodes }) => nodes.map((node) => `${id}: ${node.html.slice(0, 160)} ${node.failureSummary?.split("\n")[1] ?? ""}`));
}

/** What is wider than the page, or cut inside a box that hides it. */
export function overflowing(page) {
  return page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    const found = document.documentElement.scrollWidth > width ? [`the page is ${document.documentElement.scrollWidth} wide`] : [];
    for (const element of document.querySelectorAll("#console *:not(.hidden, .hidden *, svg *)")) {
      const box = element.getBoundingClientRect();
      if (box.width > 0 && (box.right > width + 1 || box.left < -1)) found.push(`${element.tagName}.${element.className} from ${box.left} to ${box.right}`);
      const isText = [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.data.trim() !== "");
      // The space at the end of a line may hang out of its box: it is less than half a letter high.
      const space = parseFloat(getComputedStyle(element).fontSize) / 2;
      if (isText && element.scrollWidth > element.clientWidth + space && getComputedStyle(element).display !== "inline") found.push(`${element.tagName}.${element.className} cuts its text`);
    }
    return found;
  });
}
