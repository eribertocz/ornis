// The console beside its approved sketch (EXP-7.5): the same sentences, and no more questions,
// actions or typed fields in any task.
import { pathToFileURL } from "node:url";
import { join } from "node:path";
import { REPOSITORY } from "../../scripts/files.mjs";
import { SHEET } from "../server/story-tasks.mjs";
import { finishedBackup, finishedDevices, LIVE_STORIES, STORIES, TASK, taskAt } from "../server/story.mjs";
import { expect, InventedServer, say, test } from "./support.mjs";

const SKETCH = pathToFileURL(join(REPOSITORY, "spec/behavior/sketches/catalog/0.3.0.html")).href;

const HEX = /^([0-9A-F]{2}:){3}[0-9A-F]{2}:?$/;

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
  // The errors with a text of `texts.md`, which wins.
  "restore-1-failure": null,
  "seals-failure": null,
  "backup-settings-failure": null,
  "last-administrator": null,
  // The code, the key and the link of the sketch are of its own invention, and so is the group that it asks.
  "check-code-sheet": [HEX],
  "rotate-recovery-confirm": [/(?:grupo|group) 7/i],
  "invitation-away": [/\/link#/],
  // The key starts covered (BKP-2.2), so its groups and "I have kept it" come with a press; and the rule
  // asks to say that it may be kept in a password manager.
  "rotate-recovery-key": [/^[A-Z0-9-]{2,4}$/, /^(Ya la guardé|I have kept it)$/, /^(Lo más seguro|Printing it)/],
  // The room is that of the last good backup, and not a rounded one.
  "backup-settings": [/^(Ocuparán unos|They will take about) /],
  // The name of a file is that of BKP-2.1.
  "restore-1": [/^ornis-backup-/],
  // The line keeps every other line of the file byte for byte, which that of the sketch does not (#438).
  "names-computer": [/^\$h="\$env:windir/],
  // Both roles are joined as in "People and roles".
  "restore-3": [/, Auditor$/],
};

/** The lines that a person reads in the page, without the viewer of the sketches. */
const linesOf = (page) =>
  page.evaluate(() => {
    const main = document.querySelector("main:not(.ghost)");
    for (const extra of main.querySelectorAll(".sketchline, .face.busy, .face.done, .hidden, .sr")) extra.remove();
    const words = main.innerText.replaceAll(/[\u200b\u00ad\u2060]/g, "").split("\n").map((line) => line.replaceAll(/\s+/g, " ").trim());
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
  "pause Ornis": { from: "pause", press: ["pause.go"], ends: "console.home.paused", then: (server) => server.answer("pauseOrnis", () => STORIES.paused[1](server) && undefined) },
  "invite a person": { from: "invite", fill: { "field.name": "Elena Paz" }, press: ["invite.go"], ends: "invitation.compare" },
  "cancel an invitation": { from: "pending", press: ["pending.cancel"], ends: "pending.cancelled" },
  "keep the sheet of the new code": { from: "rotate-keys-done", press: ["keys.kept"], ends: "other.pause" },
  "take the passkey of a lost device": { from: "change-role", press: ["people.lost", "people.lost-go"], ends: "people.devices" },
  "remove a person": { from: "change-role", press: ["people.remove", "people.remove"], ends: "people.roles" },
  "restore a backup": { from: "restore-1", fill: { "restore.key": SHEET.key, "restore.code": SHEET.code }, sketch: ["restore.scan", "app.next"], press: ["app.next"], ends: "restore.after", then: (server) => server.answer("checkBackupFile", () => void STORIES["restore-2"][1](server)) },
  "copy the address": { from: "address", press: ["address.copy"], ends: "address.copied" },
};

/** Presses each text in turn, the strongest place first: a dialog, then the page. */
async function walk(page, keys) {
  for (const key of keys) {
    const within = (await page.locator("dialog[open]").count()) > 0 ? page.locator("dialog[open]") : page.locator("main:not(.ghost)");
    await within.locator("a, button").filter({ hasText: say(key) }).filter({ visible: true }).first().click();
    // The camera of the sketch takes a moment, as a real one does.
    if (key === "restore.scan") await page.getByText(say("restore.scanned")).filter({ visible: true }).first().waitFor();
  }
}

/** The fields of the page where the task ends, once it is there and the page before it is gone. */
const fields = (page) => page.locator("main:not(.ghost) :is(input, textarea, select), dialog[open] :is(input, textarea, select)");

for (const [task, { from, press, sketch: pressed = press, ends, during = [], fill = {}, then = () => undefined }] of Object.entries(WALKS)) {
  test(`exp_7_5 to ${task} asks no more than the sketch`, async ({ page, open, context }) => {
    await context.grantPermissions(["clipboard-write"]);
    const sketch = await context.newPage();
    await sketch.goto(`${SKETCH}#${from}/es/light`);
    await walk(sketch, pressed);
    await expect(sketch.getByText(say(ends)).filter({ visible: true }).first()).toBeVisible({ timeout: 15_000 });
    const inSketch = await fields(sketch).count();

    const server = await new InventedServer().start();
    STORIES[from][1](server);
    if (during.length > 0) server.answer("getTask", during[0]);
    await open({ server, path: STORIES[from][0] });
    then(server);
    await page.bringToFront();
    for (const [label, value] of Object.entries(fill)) await page.getByLabel(say(label), { exact: true }).fill(value);
    await walk(page, press);
    if (during.length > 0) await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
    for (const state of during) server.tell(state);
    await expect(page.getByText(say(ends)).filter({ visible: true }).first()).toBeVisible();
    await page.waitForFunction(() => document.getAnimations().length === 0);
    expect(await fields(page).count()).toBeLessThanOrEqual(inSketch);
    expect(press.length).toBeLessThanOrEqual(pressed.length);
  });
}
