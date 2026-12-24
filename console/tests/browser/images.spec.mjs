// Each approved image of a screen, equal to the reference of its engine (EXP-7.3, TST-4.2). The images
// that the maintainer approves are committed in `references/<engine>/`, made in the official container
// of Playwright by `npm run images`; there is one test for each of them.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { CONSOLE } from "../../scripts/files.mjs";
import { expect, NAMES, test } from "./support.mjs";

const REFERENCES = join(CONSOLE, "tests/browser/references");
const SIZES = { phone: { width: 390, height: 844 }, desktop: { width: 1280, height: 800 } };
const every = NAMES.flatMap((name) => ["light", "dark"].flatMap((theme) => Object.keys(SIZES).map((size) => `${name}-${theme}-${size}`)));
const approved = existsSync(REFERENCES) ? [...new Set(readdirSync(REFERENCES, { recursive: true }).filter((file) => file.endsWith(".png")).map((file) => file.split(/[\\/]/).at(-1).slice(0, -4)))] : [];

for (const image of process.env.ALL_IMAGES ? every : approved) {
  test(`exp_7_3 ${image} is the image approved`, async ({ page, open }) => {
    const [, name, theme, size] = /^(.+)-(light|dark)-(phone|desktop)$/.exec(image);
    await page.emulateMedia({ colorScheme: theme });
    await page.setViewportSize(SIZES[size]);
    // The age of the last check would change from one second to the next.
    await page.clock.install();
    await open(name);
    await expect(page).toHaveScreenshot(`${image}.png`, { fullPage: true, animations: "disabled" });
  });
}
