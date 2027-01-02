// What a person sees before the console runs: a page whose program does not arrive, and the guide of a device that trusts
// nothing yet (NET-4.5), from the real server.
import { readFromRepository } from "../../scripts/files.mjs";
import { parseCatalog } from "../../scripts/generate/texts.mjs";
import { findings, overflowing } from "../browser/support.mjs";
import { enter, expect, test } from "./support.mjs";

/** What the server itself says, from the catalog of the programs. */
const wordsOf = (code) => {
  const texts = parseCatalog(readFromRepository(`crates/ornis-catalog/catalog/${code}.toml`));
  return { opening: texts["page.opening.text"], again: texts["page.opening.again"], guide: texts["page.guide.title"], download: texts["page.guide.download-button"] };
};
const [SPANISH, ENGLISH] = ["es", "en"].map(wordsOf);
const WIDTHS = [320, 390, 1280];
const PROGRAM = /\/assets\/[^/]+\.js$/;

for (const [how, cut] of [["never arrives", () => undefined], ["is cut", (route) => route.abort("connectionreset")]]) {
  test(`exp_2_2 a console whose program ${how} says so, with a way to open it again`, async ({ page, network }) => {
    // Only the first request of the program: the next page has its own.
    let asked = 0;
    await page.route(PROGRAM, (route) => ((asked += 1) === 1 ? cut(route) : route.continue()));
    await page.goto(`${network.origin}/record`, { waitUntil: "commit" });
    await expect(page.getByText(SPANISH.opening)).toBeVisible();
    const again = page.getByRole("link", { name: SPANISH.again });
    await expect(again).toBeVisible();
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 800 });
      expect(await overflowing(page), `${width}`).toEqual([]);
    }
    await again.click();
    await expect(page).toHaveURL(`${network.origin}/`);
    // The console took the place of the text.
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expect(page.getByText(SPANISH.opening)).toHaveCount(0);
  });
}

test("exp_2_2 the text of the server is not there once the console began", async ({ page, network }) => {
  await enter(page, network);
  await expect(page.locator(".opening")).toHaveCount(0);
  await expect(page.locator("main")).toHaveCount(1);
});

for (const [locale, words] of [["es-BO", SPANISH], ["en-GB", ENGLISH]]) {
  for (const colorScheme of ["light", "dark"]) {
    test(`net_4_5 case 10 the guide works without a script, in ${locale} and ${colorScheme}`, async ({ browser, network }) => {
      const context = await browser.newContext({ proxy: { server: network.address }, locale, colorScheme, javaScriptEnabled: false });
      const page = await context.newPage();
      const asked = [];
      page.on("request", (request) => asked.push(request.url()));
      const answer = await page.goto("http://acme.example/guide");
      expect(answer.status()).toBe(200);
      await expect(page.getByRole("heading", { level: 1 })).toHaveText(words.guide);
      await expect(page.locator("html")).toHaveAttribute("lang", locale.slice(0, 2));
      // Android is open, and Windows opens with a press.
      await expect(page.getByRole("link", { name: words.download })).toHaveCount(1);
      await page.getByText(/Windows/).first().click();
      const downloads = page.getByRole("link", { name: words.download });
      await expect(downloads).toHaveCount(2);
      for (const link of await downloads.all()) await expect(link).toHaveAttribute("href", "/root");
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 844 });
        expect(await downloads.first().evaluate((link) => link.getBoundingClientRect().right <= innerWidth), `${width}`).toBe(true);
      }
      // The fingerprint is in no form of it, and the page asks for nothing else.
      expect(await page.locator("html").innerText()).not.toMatch(/(?:[0-9a-f]{2}[: ]?){4}/i);
      expect(asked.filter((address) => !address.endsWith("/favicon.ico"))).toEqual(["http://acme.example/guide"]);
      await context.close();
    });
  }
}

test("net_4_5 the guide is accessible and fits every width", async ({ browser, network }) => {
  const context = await browser.newContext({ proxy: { server: network.address }, locale: "es-BO", bypassCSP: true });
  const page = await context.newPage();
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme });
    await page.goto("http://acme.example/guide");
    await page.getByText(/Windows/).first().click();
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 844 });
      expect(await overflowing(page), `${width}`).toEqual([]);
      expect(await findings(page), `${width}`).toEqual([]);
    }
  }
  await context.close();
});

test("exp_7_7 a page without the script has one logo, in one ink with high contrast, with the colors of the system and on paper", async ({ browser, network }) => {
  const looks = [[{}, "on-light"], [{ colorScheme: "dark" }, "on-dark"], [{ contrast: "more" }, "ink"], [{ contrast: "more", colorScheme: "dark" }, "ink"],
    [{ forcedColors: "active", colorScheme: "dark" }, "ink"], [{ media: "print" }, "ink"], [{ media: "print", colorScheme: "dark" }, "ink"]];
  const context = await browser.newContext({ proxy: { server: network.address }, ignoreHTTPSErrors: true });
  const page = await context.newPage();
  await page.route(PROGRAM, (route) => route.abort());
  for (const address of ["http://acme.example/guide", `${network.origin}/`, `${network.origin}/signed-in?state=x&code=y`]) {
    await page.goto(address);
    for (const [asked, drawing] of looks) {
      await page.emulateMedia({ media: null, colorScheme: null, contrast: null, forcedColors: null, ...asked });
      const shown = await page.locator(".logo > *").evaluateAll((all) => all.filter((one) => one.checkVisibility()).map((one) => one.getAttribute("class")));
      expect(shown, `${address} ${JSON.stringify(asked)}`).toEqual([drawing]);
    }
  }
  await context.close();
});
