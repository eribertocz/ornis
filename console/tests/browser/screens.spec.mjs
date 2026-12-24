// Every screen in the four themes, the three widths and both languages (EXP-5.1, EXP-5.2, ENG-1.13).
import { expect, findings, NAMES, overflowing, test, THEMES, WIDTHS } from "./support.mjs";

for (const name of NAMES) {
  for (const [theme, media] of Object.entries(THEMES)) {
    for (const language of ["es", "en"]) {
      test(`eng_1_13 exp_5_1 exp_5_2 ${name} in ${theme} and ${language}`, async ({ page, open }) => {
        await page.emulateMedia(media);
        await page.setViewportSize({ width: WIDTHS[0], height: 800 });
        await open(name, { language });
        await expect(page.locator("html")).toHaveAttribute("data-theme", theme);
        for (const width of WIDTHS) {
          await page.setViewportSize({ width, height: 800 });
          expect(await overflowing(page), `${width}`).toEqual([]);
          expect(await findings(page), `${width}`).toEqual([]);
        }
      });
    }
  }
}

for (const name of NAMES) {
  test(`eng_1_13 ${name} with text at 200 % and on a phone`, async ({ page, open }) => {
    await page.setViewportSize({ width: 320, height: 800 });
    for (const language of ["es", "en"]) {
      const server = await open(name, { language });
      // The size of the text of the person is that of the root, as the settings of a browser give it.
      await page.evaluate(() => (document.documentElement.style.fontSize = "200%"));
      expect(await overflowing(page), language).toEqual([]);
      server.restore();
    }
  });

  test(`exp_5_1 ${name} with the colors of the system`, async ({ page, open }) => {
    await page.emulateMedia({ forcedColors: "active" });
    await open(name);
    expect(await overflowing(page)).toEqual([]);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  });
}
