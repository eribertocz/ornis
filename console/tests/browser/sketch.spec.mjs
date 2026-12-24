// The console beside its approved sketch (EXP-7.5): the same sentences, and no more questions,
// actions or typed fields in any task.
import { pathToFileURL } from "node:url";
import { join } from "node:path";
import { REPOSITORY } from "../../scripts/files.mjs";
import { finishedBackup, finishedDevices, LIVE_STORIES, STORIES, TASK, taskAt } from "../server/story.mjs";
import { expect, InventedServer, say, test } from "./support.mjs";

const SKETCH = pathToFileURL(join(REPOSITORY, "spec/behavior/sketches/catalog/0.3.0.html")).href;

/** What the console says in another way than the sketch, each with its reason. */
const DIFFERENT = {
  // The time of the zone is beside each hour (PRC-4.3), and the way to try again of `texts.md` follows.
  busy: null,
  // The title and the detail are those of `console.services.*`, with "Start it again" (ADM-2.8).
  "services-down": null,
  // The console says how often it checks in every state of the page.
  "services-attention": [/^(Comprobado|Checked) /],
  // The sketch moves by itself, so its step and its states are of another moment; and who began the
  // task is said as `console.task.started-by-you` does.
  task: [/^(Paso|Step) \d (de|of) \d$/, / (Listo|En curso|Pendiente|Done|Running|Pending)$/, /^La empezó usted /],
  // The hour stands alone after a colon, as in the other languages of `texts.md`.
  "task-connection-lost": [/^(Lo último que supimos|The last we knew), /],
  // How long the computer waits before it sleeps is known only once the step ran.
  "open-to-devices": [/^(Esta computadora se suspende|This computer sleeps)/],
};

/** The lines that a person reads in the page, without the viewer of the sketches. */
const linesOf = (page) =>
  page.evaluate(() => {
    const main = document.querySelector("main:not(.ghost)");
    for (const extra of main.querySelectorAll(".sketchline, .face.busy, .face.done, .hidden, .sr")) extra.remove();
    const words = main.innerText.replaceAll(/[\u200b\u00ad]/g, "").split("\n").map((line) => line.replaceAll(/\s+/g, " ").trim());
    return [...new Set(words.filter((line) => /\p{L}/u.test(line)))];
  });

for (const name of [...Object.keys(STORIES), ...Object.keys(LIVE_STORIES)]) {
  if (DIFFERENT[name] === null || name === "loading") continue;
  for (const language of ["es", "en"]) {
    test(`exp_7_5 ${name} says the sentences of the sketch in ${language}`, async ({ page, open, context }) => {
      await open(name, { language });
      const real = await linesOf(page);
      const sketch = await context.newPage();
      await sketch.setViewportSize(page.viewportSize());
      await sketch.goto(`${SKETCH}#${name}/${language}/light`);
      const missing = (await linesOf(sketch)).filter((line) => !real.includes(line) && !DIFFERENT[name]?.some((one) => one.test(line)));
      expect(missing).toEqual([]);
    });
  }
}

/** Every task that the sketch shows here: where it begins, and what a person presses, by its text. */
const WALKS = {
  "make a backup": { from: "console-a", press: ["backups.now"], ends: "progress.backup-kept", during: [taskAt("backup", 2), finishedBackup()] },
  "make a backup after three that failed": { from: "console-severe", press: ["backups.now"], ends: "progress.backup-kept", during: [finishedBackup()] },
  "allow other devices": { from: "address-only", press: ["address.allow", "address.allow", "devices.dialog-ok"], ends: "devices.first", during: [finishedDevices()] },
  "save the diagnostic report": { from: "other-tasks", press: ["other.report", "report.save"], ends: "report.saved" },
  "ask to uninstall": { from: "other-tasks", press: ["other.uninstall"], ends: "uninstall.effect" },
  "refuse a notice": { from: "console-attention", press: ["notices.not-wanted-passkey"], ends: "notices.not-wanted-done" },
  "copy the address": { from: "address", press: ["address.copy"], ends: "address.copied" },
};

/** Presses each text in turn, the strongest place first: a dialog, then the page. */
async function walk(page, keys) {
  for (const key of keys) {
    const within = (await page.locator("dialog[open]").count()) > 0 ? page.locator("dialog[open]") : page.locator("main:not(.ghost)");
    await within.locator("a, button").filter({ hasText: say(key) }).filter({ visible: true }).first().click();
  }
  return page.evaluate(() => document.querySelectorAll("main:not(.ghost) :is(input, textarea, select), dialog[open] :is(input, textarea, select)").length);
}

for (const [task, { from, press, ends, during = [] }] of Object.entries(WALKS)) {
  test(`exp_7_5 to ${task} asks no more than the sketch`, async ({ page, open, context }) => {
    await context.grantPermissions(["clipboard-write"]);
    const sketch = await context.newPage();
    await sketch.goto(`${SKETCH}#${from}/es/light`);
    const inSketch = await walk(sketch, press);
    await expect(sketch.getByText(say(ends)).filter({ visible: true }).first()).toBeVisible({ timeout: 15_000 });

    const server = await new InventedServer().start();
    STORIES[from][1](server);
    if (during.length > 0) server.answer("getTask", during[0]);
    await open({ server, path: STORIES[from][0] });
    await page.bringToFront();
    const inConsole = await walk(page, press);
    if (during.length > 0) await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
    for (const state of during) server.tell(state);
    await expect(page.getByText(say(ends)).filter({ visible: true }).first()).toBeVisible();
    expect(inConsole).toBeLessThanOrEqual(inSketch);
  });
}
