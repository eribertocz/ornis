// Each approved image of a screen, equal to the reference of its engine (EXP-7.3, TST-4.2). What the
// maintainer approves is in `approved.json`, with its date, its review and which images it has: `every`,
// each screen in light and dark, on a phone and on a desktop, in each engine; or `few`, for a state that
// has a sketch, the same four in Chromium, and in the others light on a phone and dark on a desktop. A
// state without a sketch has none: `screens.spec.mjs` watches it. The images are in `references/<engine>/`, made in the official
// container of Playwright by `npm run images`: one of the list that is missing fails, and so does
// one that nobody approved.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { CONSOLE, read, readFromRepository } from "../../scripts/files.mjs";
import { expect, NAMES, test } from "./support.mjs";

const REFERENCES = join(CONSOLE, "tests/browser/references");
const SIZES = { phone: { width: 390, height: 844 }, desktop: { width: 1280, height: 800 } };
/** The images that `few` has in the engines that are not Chromium. */
const FEW = ["light-phone", "dark-desktop"];
const approvals = JSON.parse(read("tests/browser/approved.json"));
const screens = approvals.flatMap((approval) => approval.screens.map((name) => ({ name, images: approval.images })));
const approved = screens.flatMap(({ name, images }) => ["light", "dark"].flatMap((theme) => Object.keys(SIZES).map((size) => (
  { name, theme, size, image: `${name}-${theme}-${size}`, everywhere: images === "every" || FEW.includes(`${theme}-${size}`) }
))));

test("exp_7_3 the images are those of the list, each of a screen that exists", ({ browserName }, testInfo) => {
  test.skip(testInfo.config.updateSnapshots === "all", "the images are being made");
  const folder = join(REFERENCES, browserName);
  const found = existsSync(folder) ? readdirSync(folder).map((file) => file.replace(/\.png$/, "")) : [];
  const wanted = approved.filter(({ everywhere }) => everywhere || browserName === "chromium");
  expect(found.sort()).toEqual(wanted.map(({ image }) => image).sort());
  expect(screens.filter(({ name }) => !NAMES.includes(name))).toEqual([]);
  expect(approvals.filter(({ images }) => !["every", "few"].includes(images))).toEqual([]);
  const sketched = [...readFromRepository("spec/behavior/sketches/catalog/0.3.0.html").matchAll(/^ *screen\("([^"]+)"/gm)].map(([, name]) => name);
  expect(screens.filter(({ name, images }) => images === "few" && !sketched.includes(name))).toEqual([]);
});

// To take an image Playwright adds a stylesheet that hides the caret, and in WebKit the policy of the
// page refuses it. The other tests watch the same screens, where nothing may be refused.
test.use({ refusals: true });

for (const { name, theme, size, image, everywhere } of approved) {
  test(`exp_7_3 ${image} is the image approved`, { tag: everywhere ? [] : ["@chromium-only"] }, async ({ page, open }) => {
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
