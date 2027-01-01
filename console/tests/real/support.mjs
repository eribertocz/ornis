// What the tests of the real server share: a browser that reaches an installation of its own, and a person who signs in.
import process from "node:process";
import { test as base, expect } from "@playwright/test";
import { isOfALostRequest } from "../browser/support.mjs";
import { Network } from "./network.mjs";

export { expect };

export const test = base.extend({
  /** Which installation it is: that of a first computer, or one that `world` of `browser_console.rs` names. */
  installation: ["first", { option: true }],
  network: async ({ installation }, use) => {
    const network = await new Network().start(installation);
    await use(network);
    network.stop();
  },
  context: async ({ browser, network }, use) => {
    const context = await browser.newContext({ ignoreHTTPSErrors: true, proxy: { server: network.address }, locale: "es-BO", reducedMotion: "reduce" });
    await use(context);
    await context.close();
  },
  page: async ({ context, network }, use, testInfo) => {
    const page = await context.newPage();
    // An address without what comes after `?`: what ties a sign-in is in no line, also when it is invented.
    const note = (what, address, more = "") => network.note(`${what} ${address.split(/[?#]/)[0]} ${more}`);
    const says = (text) => network.note(`the page says ${String(text).replaceAll(/[?#][^\s'")]*/g, "")}`);
    page.on("console", (one) => says(`${one.type()}: ${one.text()}`));
    page.on("pageerror", says);
    page.on("request", (one) => one.isNavigationRequest() && note("asks", one.url()));
    page.on("response", (one) => one.request().isNavigationRequest() && note("answered", one.url(), one.status()));
    page.on("requestfailed", (one) => note("failed", one.url(), one.failure()?.errorText));
    page.on("framenavigated", (frame) => note("is at", frame.url()));
    page.on("crash", () => network.note("the page crashed"));
    const complaints = [];
    page.on("pageerror", (error) => isOfALostRequest(error) || complaints.push(`error: ${error}`));
    page.on("dialog", (dialog) => (complaints.push(`dialog: ${dialog.message()}`), dialog.dismiss()));
    await use(page);
    // What the browser and the network did, for who reads why it failed in an engine that is not at hand.
    if (testInfo.status !== testInfo.expectedStatus) process.stdout.write(`${testInfo.title}\n${network.notes.join("\n")}\n`);
    expect(complaints).toEqual([]);
  },
});

/** Signs in as `person`, from the page that the console shows to whoever has no session. */
export async function enter(page, network, person = "eva") {
  network.person = person;
  await page.goto(`${network.origin}/sign-in`);
  await expect(page).toHaveURL(`${network.origin}/`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
}
