// The tests in the browsers (TST-2): the three engines, in the official container of Playwright.
import { defineConfig, devices } from "@playwright/test";

const ENGINES = { chromium: devices["Desktop Chrome"], firefox: devices["Desktop Firefox"], webkit: devices["Desktop Safari"] };
const chosen = process.env.ENGINE ? [process.env.ENGINE] : Object.keys(ENGINES);

export default defineConfig({
  testDir: "tests/browser",
  testMatch: "*.spec.mjs",
  fullyParallel: true,
  forbidOnly: true,
  // A test that fails once is a defect: it is never tried again (TST-1.3).
  retries: 0,
  workers: process.env.CI ? 4 : 6,
  reporter: process.env.CI ? [["dot"], ["github"]] : [["dot"]],
  timeout: 30_000,
  expect: { timeout: 5_000, toHaveScreenshot: { maxDiffPixelRatio: 0.001 } },
  snapshotPathTemplate: "tests/browser/references/{projectName}/{arg}{ext}",
  use: { locale: "es-BO", contextOptions: { reducedMotion: "reduce" }, trace: "off" },
  // The words and the actions of a page are the same in every engine: one is enough to compare them.
  projects: chosen.map((name) => ({ name, use: ENGINES[name], testIgnore: name === "chromium" ? [] : ["sketch.spec.mjs"], grepInvert: name === "chromium" ? [] : /@chromium-only/ })),
});
