// Each approved image of a screen, equal to the reference of its engine (EXP-7.3, TST-4.2). What the
// maintainer approves is in `approved.json`, with its date and its review: each screen in light and
// dark, on a phone and on a desktop. The images are in `references/<engine>/`, made in the official
// container of Playwright by `npm run images`: one of the list that is missing fails, and so does
// one that nobody approved.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { CONSOLE, read } from "../../scripts/files.mjs";
import { expect, NAMES, test } from "./support.mjs";

const REFERENCES = join(CONSOLE, "tests/browser/references");
const SIZES = { phone: { width: 390, height: 844 }, desktop: { width: 1280, height: 800 } };
const screens = JSON.parse(read("tests/browser/approved.json")).flatMap((approval) => approval.screens);
const approved = screens.flatMap((name) => ["light", "dark"].flatMap((theme) => Object.keys(SIZES).map((size) => ({ name, theme, size, image: `${name}-${theme}-${size}` }))));

test("exp_7_3 the images are those of the list, each of a screen that exists", ({ browserName }, testInfo) => {
  test.skip(testInfo.config.updateSnapshots === "all", "the images are being made");
  const folder = join(REFERENCES, browserName);
  const found = existsSync(folder) ? readdirSync(folder).map((file) => file.replace(/\.png$/, "")) : [];
  expect(found.sort()).toEqual(approved.map(({ image }) => image).sort());
  expect(screens.filter((name) => !NAMES.includes(name))).toEqual([]);
});

// To take an image Playwright adds a stylesheet that hides the caret, and in WebKit the policy of the
// page refuses it. The other tests watch the same screens, where nothing may be refused.
test.use({ refusals: true });

for (const { name, theme, size, image } of approved) {
  test(`exp_7_3 ${image} is the image approved`, async ({ page, open }) => {
    await page.emulateMedia({ colorScheme: theme });
    await page.setViewportSize(SIZES[size]);
    // The age of the last check would change from one second to the next.
    await page.clock.install();
    await open(name);
    // From the top, as a person opens it: what covers the page is drawn over the part in sight.
    await page.evaluate(() => scrollTo(0, 0));
    await expect(page).toHaveScreenshot(`${image}.png`, { fullPage: true, animations: "disabled" });
  });
}
