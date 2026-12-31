// Every screen with the keyboard alone (EXP-5.2, WCAG 2.1.1, 2.4.3, 2.4.7, 2.4.11, 2.5.8).
import { expect, NAMES, say, test } from "./support.mjs";

const REACHABLE = "a[href], button, summary, input, textarea, [tabindex='0']";

/** What has the focus: its position among the reachable ones, and whether a person sees it. */
const focused = (page) =>
  page.evaluate((selector) => {
    const element = document.activeElement;
    const within = document.querySelector("dialog[open]") ?? document;
    // Of the options of a group the keyboard reaches the one that is chosen; the arrows, the others.
    const reached = (one) => one.getClientRects().length > 0 && one.checkVisibility() && !one.closest("[inert]") && (one.type !== "radio" || one.checked);
    const all = [...within.querySelectorAll(selector)].filter(reached);
    const box = element.getBoundingClientRect();
    // An option is drawn by the element beside it, and an answer of a question by the one around it.
    const drawn = element.closest(".choice") ?? (element.type === "radio" ? element.nextElementSibling : element);
    const style = getComputedStyle(drawn);
    const seen = box.top >= 0 && box.bottom <= innerHeight + 1;
    return { index: all.indexOf(element), count: all.length, ring: style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 2, seen, height: drawn.getBoundingClientRect().height, text: element.textContent };
  }, REACHABLE);

for (const name of NAMES) {
  test(`exp_5_2 ${name} with the keyboard alone`, async ({ page, open }) => {
    await page.setViewportSize({ width: 768, height: 900 });
    await open(name);
    // From the first one, which receives its ring once the keyboard comes back to it.
    const within = (await page.locator("dialog[open]").count()) > 0 ? page.locator("dialog[open]") : page;
    const reachable = within.locator(REACHABLE).and(page.locator(":not([type=radio]:not(:checked))"));
    if ((await reachable.count()) === 0) {
      // A page that only tells something has its title said aloud.
      await expect(page.getByRole("heading", { level: 1 })).toBeFocused();
      return;
    }
    await reachable.first().focus();
    const { count } = await focused(page);
    if (count > 1) await page.keyboard.press("Tab");
    if (count > 1) await page.keyboard.press("Shift+Tab");
    for (let index = 0; index < count; index += 1) {
      if (index > 0) await page.keyboard.press("Tab");
      const here = await focused(page);
      expect(here.index, `${here.text}`).toBe(index);
      expect(here.ring, `the ring of ${here.text}`).toBe(true);
      await expect.poll(async () => (await focused(page)).seen, { message: `${here.text} is in sight` }).toBe(true);
      expect(here.height, `${here.text}`).toBeGreaterThanOrEqual(24);
    }
  });
}

test("exp_5_2 a dialog keeps the focus, closes with Escape and gives the focus back", async ({ page, open }) => {
  await open("other-tasks");
  const uninstall = page.getByRole("button", { name: say("other.uninstall") });
  await uninstall.focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: say("uninstall.title") });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("button", { name: say("app.cancel") })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(uninstall).toBeFocused();
});

test("exp_5_2 the title of a new page receives the focus, and the title of the window says it", async ({ page, open }) => {
  await open("console-a");
  await page.getByRole("link", { name: say("record.title") }).press("Enter");
  await expect(page.getByRole("heading", { level: 1, name: say("record.title") })).toBeFocused();
  await expect(page).toHaveTitle(`${say("record.title")} · Ornis`);
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
});
