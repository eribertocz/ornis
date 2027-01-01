// What the tests of the real server share: a browser that reaches an installation of its own, and a person who signs in.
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
  page: async ({ context }, use) => {
    const page = await context.newPage();
    const complaints = [];
    page.on("pageerror", (error) => isOfALostRequest(error) || complaints.push(`error: ${error}`));
    page.on("dialog", (dialog) => (complaints.push(`dialog: ${dialog.message()}`), dialog.dismiss()));
    await use(page);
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
