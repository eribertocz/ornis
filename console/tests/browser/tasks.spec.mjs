// The tasks of the pages of #394, with a person in front of them: what each asks, what it sends, and
// how it ends.
import { expect, InventedServer, say, test, whole } from "./support.mjs";
import { example } from "../server/invented.mjs";
import { TASK } from "../server/story.mjs";
import { confirmed, ELENA, failedRestore, FILE, finishedRestore, LUCIA, NEW_CODE, OUTCOME, problemOf, question, READING, READY, restoreAt, SHEET, UNDO } from "../server/story-tasks.mjs";

const button = (page, key, values) => page.getByRole("button", { name: say(key, values), exact: true });
const field = (page, key) => page.getByLabel(say(key), { exact: true });
const title = (page) => page.getByRole("heading", { level: 1 });
const bodies = (server, name) => server.requests(name).map(({ body }) => body);

async function start(open, path, prepare = () => undefined) {
  const server = await new InventedServer().start();
  prepare(server);
  await open({ server, path });
  return server;
}

const typeSheet = async (page) => {
  await field(page, "restore.key").fill(` ${SHEET.key.toLowerCase().match(/.{1,4}/g).join(" ")}\n`);
  await field(page, "restore.code").fill(SHEET.code.replaceAll(":", " ").toLowerCase());
};

test("bkp_5_1 adm_1_8 prc_7_8 a restore: the file, its sheet, the reading, the effect, the fresh sign-in, the people and the outcome", async ({ page, open }) => {
  const server = await start(open, "/restore");
  // What the file is, before anything is asked.
  await expect(page.getByRole("main")).toContainText(FILE.file);
  await expect(page.getByText(say("restore.file-of", { size: "5,9 GB", moment: "2026-12-23 02:30 (America/La_Paz)" }))).toBeVisible();
  await expect(page.getByText(say("progress.step", { step: 1, all: 4 }))).toBeVisible();
  await button(page, "app.next").click();
  await expect(page.getByText(say("restore.key-wrong"))).toBeVisible();
  await expect(field(page, "restore.key")).toBeFocused();
  expect(server.requests("checkBackupFile")).toHaveLength(0);
  await typeSheet(page);
  await expect(page.getByText(say("restore.key-wrong"))).toHaveCount(0);
  server.answer("checkBackupFile", () => void server.change("getRestore", (restore) => (restore.checked = READING)));
  await button(page, "app.next").click();
  await expect(title(page)).toHaveText(say("restore.reading"));
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
  expect(bodies(server, "checkBackupFile")).toMatchObject([{ folder: FILE.folder, file: FILE.file }]);
  server.change("getRestore", (restore) => (restore.checked = READY));
  await expect(title(page)).toHaveText(say("restore.effect"));
  for (const words of [say("restore.after"), say("restore.after-why"), say("restore.pause", { minutes: 12 }), say("console.confirmation.sign-again")]) await expect(page.getByText(words)).toBeVisible();
  server.refuse("startRestore", "ConfirmationRequired");
  await button(page, "restore.go").click();
  await expect(page).toHaveURL(/\/confirmation$/);
  expect(bodies(server, "startRestore")).toEqual([{ file: FILE.file, without: null }]);

  server.answer("getTask", restoreAt(3));
  await page.goto(`${server.address}/tasks/${TASK}`);
  await expect(title(page)).toHaveText(say("restore.title.running"));
  await expect(page.getByText(say("task.wait"))).toBeVisible();
  server.change("getRestore", (restore) => Object.assign(restore, { task: TASK, question: question("people") }));
  server.tell(restoreAt(5, { question: "people" }));
  await expect(title(page)).toHaveText(say("restore.people.title"));
  await expect(page.getByRole("checkbox", { checked: true })).toHaveCount(5);
  await page.getByRole("checkbox", { name: /Joaquín Vega/ }).uncheck();
  await button(page, "restore.people.go").click();
  await expect.poll(() => bodies(server, "confirmRestoredPeople")).toEqual([{ deactivated: [example("getPeople").people[4].person] }]);
  server.change("getRestore", (restore) => Object.assign(restore, { question: null, task: null, outcome: { ...OUTCOME, not_given: ["Elena Paz"], from_backup: ["authority", "ceyx"] } }));
  server.tell(finishedRestore());
  await expect(title(page)).toHaveText(say("restore.done"));
  for (const words of ["Elena Paz", say("restore.part.authority"), "Ceyx", OUTCOME.archive]) await expect(page.getByRole("main")).toContainText(words);
  await expect(page.getByText(say("task.wait"))).toHaveCount(0);
});

test("bkp_5_1 a file that is refused changes nothing, says why, and keeps what was typed", async ({ page, open }) => {
  const server = await start(open, "/restore");
  for (const [code, text] of [["ORN_BKP_KEY_WRONG", "error.restore-key"], ["ORN_BKP_SIGNATURE_INVALID", "error.restore-check-code"], ["ORN_BKP_INCOMPLETE", "error.restore-damaged"]]) {
    await typeSheet(page);
    server.answer("checkBackupFile", () => void server.change("getRestore", (restore) => (restore.checked = { ...READY, state: "refused", found: null, problem: problemOf(code, text) })));
    await button(page, "app.next").click();
    await expect(page.getByRole("alert").filter({ hasText: code })).toContainText(say(`${text}.next`));
    await expect(field(page, "restore.key")).toHaveValue(/age-/);
  }
  expect(server.requests("startRestore")).toHaveLength(0);
});

test("bkp_5_1 another folder of the computer of Ornis is looked at, and a file of it is chosen", async ({ page, open }) => {
  const server = await start(open, "/restore");
  await button(page, "restore.file-other").click();
  await expect(page.getByRole("radio", { checked: true })).toHaveCount(1);
  server.answer("getRestoreFiles", ({ query }) => ({ ...example("getRestoreFiles"), path: query.folder, folder: { label: null, place: query.folder }, files: [] }));
  await field(page, "restore.other-folder").fill("D:\\Copias");
  await button(page, "restore.look-in-folder").click();
  await expect(page.getByText(say("restore.none-in-folder", { folder: "D:\\Copias" }))).toBeVisible();
  await expect(page.getByText(say("restore.none-in-folder-hint", { example: "C:\\ornis-copies" }))).toBeVisible();
  await expect(button(page, "app.next")).toHaveAttribute("aria-disabled", "true");
  expect(server.requests("getRestoreFiles").at(-1).query).toEqual({ folder: "D:\\Copias" });
});

test("bkp_5_1 going back from the effect forgets the file and what was typed", async ({ page, open }) => {
  const server = await start(open, "/restore", (one) => one.change("getRestore", (restore) => (restore.checked = READY)));
  server.answer("forgetBackupFile", () => void server.change("getRestore", (restore) => (restore.checked = null)));
  await button(page, "app.back").click();
  await expect(title(page)).toHaveText(say("restore.title"));
  expect(server.requests("forgetBackupFile")).toHaveLength(1);
});

test("bkp_5_13 a part that cannot be read is never the first offer, and says what is lost before it goes on", async ({ page, open }) => {
  const server = await start(open, "/restore", (one) => one.change("getRestore", (restore) => (restore.checked = READY)));
  await expect(button(page, "restore.partial-go")).toHaveCount(0);
  const failed = failedRestore(problemOf("ORN_BKP_INCOMPLETE", "error.backup-incomplete", { item: "Accipiter" }));
  server.answer("getTask", failed);
  await page.goto(`${server.address}/tasks/${TASK}`);
  await expect(page.getByText(say("restore.as-before"))).toBeVisible();
  await expect(button(page, "restore.partial-go")).toHaveCount(0);
  server.change("getRestore", (restore) => (restore.unreadable = "accipiter"));
  await page.reload();
  await button(page, "restore.partial-go").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText(say("restore.partial-question", { item: "Accipiter" }));
  await expect(dialog.getByRole("button", { name: say("app.cancel") })).toBeFocused();
  expect(server.requests("startRestore")).toHaveLength(0);
  await dialog.getByRole("button", { name: say("restore.partial-go") }).click();
  await expect.poll(() => bodies(server, "startRestore")).toEqual([{ file: FILE.file, without: "accipiter" }]);
});

test("bkp_5_13 an undo that stopped goes on without that part, here or where its sheet is typed", async ({ page, open }) => {
  const failed = { ...failedRestore(problemOf("ORN_BKP_INCOMPLETE", "error.restore-unreadable", { item: "ceyx" })), kind: "restore_undo" };
  const server = await start(open, `/tasks/${TASK}`, (one) => {
    one.answer("getTask", failed);
    one.change("getRestore", (restore) => Object.assign(restore, { undo: UNDO, unreadable: "ceyx" }));
  });
  const dialog = page.getByRole("dialog");
  const without = { recovery: null, check_code: null, without: "ceyx" };
  await button(page, "restore.partial-go").click();
  await expect(dialog).toContainText(say("restore.partial-question", { item: "Ceyx" }));
  await dialog.getByRole("button", { name: say("restore.partial-go") }).click();
  await expect.poll(() => bodies(server, "undoRestore")).toEqual([without]);
  server.change("getRestore", (restore) => (restore.undo = { ...UNDO, needs_sheet: true }));
  await page.goto(`${server.address}/tasks/${TASK}`);
  await page.locator("section").getByRole("link", { name: say("restore.undo") }).click();
  const panel = page.locator(".panel");
  await panel.getByRole("button", { name: say("restore.partial-go") }).click();
  await expect(panel.getByText(say("restore.key-wrong"))).toBeVisible();
  await field(page, "restore.key").last().fill(SHEET.key);
  await field(page, "restore.code").last().fill(SHEET.code);
  await panel.getByRole("button", { name: say("restore.partial-go") }).click();
  await dialog.getByRole("button", { name: say("restore.partial-go") }).click();
  await expect.poll(() => bodies(server, "undoRestore").at(-1).without).toBe("ceyx");
});

test("bkp_5_6 when nobody would manage Ornis, a person is named or an administrator is created", async ({ page, open, context }) => {
  const server = await start(open, `/tasks/${TASK}`, (one) => {
    one.answer("getTask", restoreAt(5, { question: "administrator" }));
    one.change("getRestore", (restore) => Object.assign(restore, { task: TASK, question: question("administrator") }));
  });
  await expect(title(page)).toHaveText(say("restore.administrator.title"));
  await button(page, "restore.administrator.name-it").click();
  await expect.poll(() => bodies(server, "nameRestoredAdministrator")).toEqual([{ person: LUCIA }]);
  await page.getByRole("radio", { name: say("restore.administrator.new") }).check();
  await button(page, "app.next").click();
  await expect(page.getByText(say("field.name-empty"))).toBeVisible();
  await field(page, "restore.administrator.new-name").fill("Mariana Rojas (2)");
  server.answer("createRestoredAdministrator", () => void server.change("getRestore", (restore) => (restore.question.registering = true)));
  await button(page, "app.next").click();
  const [beside] = await Promise.all([context.waitForEvent("page"), page.getByRole("link", { name: say("restore.administrator.passkey") }).click()]);
  await expect(beside).toHaveURL(/\/restore\/administrator$/);
  expect(bodies(server, "createRestoredAdministrator")).toEqual([{ name: "Mariana Rojas (2)" }]);
  await expect(page.getByText(say("passkey.beside"))).toBeVisible();
});

test("bkp_5_5 the undo says what is lost, asks for the sheet only when the keys changed, and its file may be deleted", async ({ page, open }) => {
  const server = await start(open, "/restore", (one) => one.change("getRestore", (restore) => (restore.undo = UNDO)));
  await button(page, "restore.undo").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText(say("return.restore", { time: "2026-12-23 10:45 (America/La_Paz)", new: "0.3.0" }));
  await dialog.getByRole("button", { name: say("restore.undo") }).click();
  await expect.poll(() => bodies(server, "undoRestore")).toEqual([{ recovery: null, check_code: null, without: null }]);
  server.change("getRestore", (restore) => (restore.undo = { ...UNDO, needs_sheet: true }));
  await page.goto(`${server.address}/restore`);
  const panel = page.locator(".panel");
  await panel.getByRole("button", { name: say("restore.undo") }).click();
  await expect(panel.getByText(say("restore.key-wrong"))).toBeVisible();
  await expect(dialog).toHaveCount(0);
  await panel.getByRole("button", { name: say("restore.archive-delete") }).click();
  await expect(dialog).toContainText(say("restore.archive-delete-effect"));
  server.answer("deleteArchive", () => void server.change("getRestore", (restore) => (restore.undo = null)));
  await dialog.getByRole("button", { name: say("restore.archive-delete") }).click();
  await expect(page.getByText(say("restore.archive-deleted"))).toBeVisible();
  await expect(panel).toHaveCount(0);
});

const dialogGo = (page, key) => page.getByRole("dialog").getByRole("button", { name: say(key), exact: true }).click();

test("sec_5_4 exp_2_3 the keys are rotated with the key in use, after the pause is stated, and the new code waits for its sheet", async ({ page, open }) => {
  const server = await start(open, "/keys");
  await expect(page.getByText(/^Ornis .* 3 minutos$/)).toBeVisible();
  await button(page, "keys.go").click();
  await expect(page.getByText(say("restore.key-wrong"))).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("link", { name: say("recovery-key.lost.link") })).toHaveAttribute("href", "/keys/recovery");
  await field(page, "sheet.key").fill(SHEET.key);
  await button(page, "keys.go").click();
  await expect(page.getByRole("dialog")).toContainText(/3 minutos/);
  expect(server.requests("rotateKeys")).toHaveLength(0);
  const running = example("rotateKeys");
  server.answer("getTask", running);
  await dialogGo(page, "keys.go");
  await expect(page).toHaveURL(new RegExp(`/tasks/${TASK}$`));
  expect(bodies(server, "rotateKeys")).toEqual([{ recovery: SHEET.key, with_root: false }]);
  await expect(page.getByText(say("task.wait"))).toBeVisible();
  server.change("getKeys", (keys) => Object.assign(keys, { new_code: NEW_CODE, still: ["domain"] }));
  server.tell({ ...running, state: "finished", ended: "2026-12-23T10:46:00-04:00", seconds_left: null, steps: running.steps.map((step) => ({ ...step, state: "done" })) });
  await expect(title(page)).toHaveText(say("keys.done"));
  await expect(page.getByText(say("keys.still.domain"))).toBeVisible();
  await button(page, "keys.print-sheet").click();
  await expect(page.getByRole("img", { name: say("sheet.code-qr") })).toBeVisible();
  await expect(page.locator(".paper .key")).toHaveCount(0);
  await button(page, "app.go-back").click();
  await button(page, "keys.kept").click();
  await expect.poll(() => bodies(server, "keepCheckCode")).toEqual([{ fingerprint: NEW_CODE.fingerprint }]);
});

test("sec_5_3 the certificate of the devices is apart, and says what every device must then do", async ({ page, open }) => {
  const server = await start(open, "/keys");
  await field(page, "sheet.key").fill(SHEET.key);
  await page.getByRole("button", { name: say("keys.root") }).click();
  await expect(page.getByRole("dialog")).toContainText(say("keys.root-effect"));
  await dialogGo(page, "keys.root-go");
  await expect.poll(() => bodies(server, "rotateKeys")).toEqual([{ recovery: SHEET.key, with_root: true }]);
});

/** The page of the new key, as the return of the fresh sign-in opens it. */
async function atNewKey(open, prepare = () => undefined) {
  return start(open, "/keys/recovery", (server) => {
    confirmed(server, { operation: "makeRecoveryKey", recovery_key: example("makeRecoveryKey") });
    prepare(server);
  });
}
const { groups, asked } = example("makeRecoveryKey");

test("bkp_2_11 a new recovery key first asks for the one in use, and is confirmed", async ({ page, open }) => {
  const server = await start(open, "/keys/recovery", (one) => one.refuse("makeRecoveryKey", "ConfirmationRequired"));
  await expect(page.getByRole("heading", { name: say("recovery-key.in-use") })).toBeVisible();
  await field(page, "sheet.key").fill(SHEET.key.slice(0, -1));
  await button(page, "recovery-key.create").click();
  await expect(page.getByText(say("restore.key-wrong"))).toBeVisible();
  await field(page, "sheet.key").fill(SHEET.key);
  await button(page, "recovery-key.create").click();
  await expect(page.getByRole("dialog")).toContainText(say("recovery-key.dialog"));
  await dialogGo(page, "recovery-key.create");
  await expect(page).toHaveURL(/\/confirmation$/);
  expect(bodies(server, "makeRecoveryKey")).toEqual([{ recovery: SHEET.key }]);
});

test("bkp_2_11 another key than the one in use changes nothing, and the page says the way without it", async ({ page, open }) => {
  await start(open, "/keys/recovery", (server) => confirmed(server, { operation: "makeRecoveryKey", state: "refused", problem: problemOf("ORN_BKP_KEY_WRONG", "error.recovery-key-other") }));
  await expect(page.locator(".trouble")).toContainText(say("error.recovery-key-other.next"));
  await expect(button(page, "recovery-key.lost.link")).toBeVisible();
});

test("bkp_2_11 who lost the key does one step on the computer of Ornis, and the page goes on by itself", async ({ page, open, context }) => {
  await context.grantPermissions(["clipboard-write"]).catch(() => undefined);
  const server = await start(open, "/keys/recovery");
  await button(page, "recovery-key.lost.link").click();
  await expect(title(page)).toHaveText(say("recovery-key.lost.title"));
  await expect(page.getByText(say("recovery-key.lost.windows", { command: example("getKeys").lost.command }))).toBeVisible();
  await expect(page.getByText(say("recovery-key.lost.why"))).toBeVisible();
  server.change("getKeys", ({ lost }) => (lost.allowed = true));
  await expect(page.getByText(say("recovery-key.lost.allowed"))).toBeVisible({ timeout: 10_000 });
  await button(page, "recovery-key.create").click();
  await expect(page.getByRole("dialog")).toContainText(say("recovery-key.lost.devices"));
  await dialogGo(page, "recovery-key.create");
  await expect.poll(() => bodies(server, "makeRecoveryKey")).toEqual([{ recovery: null }]);
});

test("bkp_2_2 the new key starts covered, is printed whole, and is in force once its group is typed", async ({ page, open }) => {
  const server = await atNewKey(open);
  await expect(page.getByText(groups[8], { exact: true })).toHaveCount(0);
  await expect(button(page, "keys.print-sheet")).toHaveAttribute("aria-disabled", "true");
  await button(page, "recovery-key.show").click();
  await expect(page.getByText(groups[8], { exact: true })).toBeVisible();
  await button(page, "keys.print-sheet").click();
  await expect(page.getByRole("img", { name: say("sheet.qr") })).toBeVisible();
  await expect(page.locator(".paper .group")).toHaveText(groups);
  await button(page, "app.go-back").click();
  await button(page, "keys.kept").click();
  await expect(page.getByText(groups[7], { exact: true })).toHaveCount(0);
  const slot = page.getByRole("textbox", { name: say("recovery-key.group", { number: asked }) });
  await expect(slot).toBeFocused();
  server.answer("confirmRecoveryKey", { refusal: problemOf(null, "error.recovery-key-group", { number: String(asked) }) });
  await slot.fill("ZZZZ");
  await slot.press("Enter");
  await expect(page.getByRole("alert").filter({ hasText: say("error.recovery-key-group.happened", { number: asked }) })).toBeVisible();
  server.answer("confirmRecoveryKey", { earlier_folders: [{ label: "Vieja", place: "F:" }] });
  await slot.fill(groups[8].toLowerCase());
  await slot.press("Enter");
  await expect(page).toHaveURL(/\/other-tasks$/);
  await expect(page.locator(".toast")).toContainText(say("recovery-key.changed"));
  await expect(page.locator(".toast")).toContainText("«Vieja» (F:)");
  expect(server.requests("forgetRecoveryKey")).toHaveLength(0);
});

test("bkp_2_11 a new key that nobody confirmed is forgotten when its page closes, here and in ornis", async ({ page, open }) => {
  const server = await atNewKey(open);
  await button(page, "recovery-key.show").click();
  server.change("getSession", (session) => (session.confirmed = false));
  await page.locator(".back").click();
  await expect.poll(() => server.requests("forgetRecoveryKey").length).toBe(1);
  await expect(page.getByRole("heading", { name: say("recovery-key.in-use") })).toBeVisible();
  expect(await page.content()).not.toContain(groups[8]);
});

test("acs_6_6 to invite takes a name, a role and one button, and the link is there at once", async ({ page, open }) => {
  const server = await start(open, "/people/invite");
  await expect(page.getByRole("radio", { name: new RegExp(say("role.reader")) })).toBeChecked();
  await button(page, "invite.go").click();
  await expect(page.getByText(say("field.name-empty"))).toBeVisible();
  await field(page, "field.name").fill(" Elena Paz ");
  await field(page, "field.name").press("Enter");
  await expect(title(page)).toHaveText(say("invitation.title", { name: "Elena Paz" }));
  expect(bodies(server, "invitePerson")).toEqual([{ name: "Elena Paz", mail: null, role: "reader", auditor: false }]);
  // One code at a time.
  await expect(page.locator(".qr")).toHaveCount(1);
  await button(page, "invitation.prepared").click();
  await expect(page.getByRole("img", { name: say("invitation.qr") })).toBeVisible();
  await expect(page.locator(".qr")).toHaveCount(1);
  server.change("getLinkState", (link) => (link.state = "entered"));
  await expect(page.getByText(say("invitation.entered", { name: "Elena Paz" }))).toBeVisible({ timeout: 10_000 });
  await expect(page.locator(".qr")).toHaveCount(0);
});

test("acs_6_2 a link is shown once: opened again, its page offers another", async ({ page, open }) => {
  const server = await start(open, `/people/${ELENA}`);
  await button(page, "pending.again").click();
  await expect(page.locator(".qr")).toBeVisible();
  await page.reload();
  await expect(page.getByText(say("invitation.gone"))).toBeVisible();
  await expect(page.locator(".qr")).toHaveCount(0);
  await page.goto(`${server.address}/people/${ELENA}`);
  await button(page, "pending.cancel").click();
  await expect(page.getByText(say("pending.cancelled"))).toBeVisible();
  expect(server.requests("cancelInvitation")).toHaveLength(1);
});

test("acs_3_5 a role is changed at once, and an administrator is named only after the question and the fresh sign-in", async ({ page, open }) => {
  const server = await start(open, `/people/${LUCIA}`);
  await expect(button(page, "app.save-change")).toHaveAttribute("aria-disabled", "true");
  await page.getByRole("radio", { name: new RegExp(say("role.reader")) }).check();
  await button(page, "app.save-change").click();
  await expect(page.locator(".toast")).toContainText(say("people.changed", { name: "Lucía Fernández", role: say("role.reader") }));
  expect(bodies(server, "changeRole")).toEqual([{ role: "reader", auditor: false }]);
  server.refuse("changeRole", "ConfirmationRequired");
  await page.goto(`${server.address}/people/${LUCIA}`);
  await page.getByRole("radio", { name: new RegExp(say("role.administrator")) }).check();
  await button(page, "app.save-change").click();
  await expect(page.getByRole("dialog")).toContainText(say("people.name-effect"));
  await dialogGo(page, "app.save-change");
  await expect(page).toHaveURL(/\/confirmation$/);
  confirmed(server, { operation: "changeRole", parameters: { name: "Lucía Fernández", role: "administrator" } });
  await page.goto(`${server.address}/people/${LUCIA}`);
  await expect(page.locator(".toast")).toContainText(say("people.changed", { name: "Lucía Fernández", role: say("role.administrator") }));
});

test("exp_3_2 what takes the access of a person away is asked first, with its effect, and deactivating is undone", async ({ page, open }) => {
  const server = await start(open, `/people/${LUCIA}`);
  await button(page, "people.deactivate").click();
  await expect(page.getByRole("dialog")).toContainText(say("people.deactivate-effect"));
  expect(server.requests("deactivatePerson")).toHaveLength(0);
  await dialogGo(page, "people.deactivate");
  await button(page, "app.undo").click();
  await expect.poll(() => server.requests("activatePerson").length).toBe(1);
  await button(page, "people.lost").click();
  await dialogGo(page, "people.lost-go");
  await expect(page.locator(".toast")).toContainText(say("people.device.phone", { name: "Android" }));
  expect(server.requests("removePasskey").map(({ path }) => path)).toEqual([{ person: LUCIA, passkey: "3b" }]);
  await button(page, "people.remove").click();
  await expect(page.getByRole("dialog").getByRole("button", { name: say("app.cancel") })).toBeFocused();
  await dialogGo(page, "people.remove");
  await expect(page).toHaveURL(/\/people$/);
  await expect(page.locator(".toast")).toContainText(say("people.removed-done", { name: "Lucía Fernández" }));
});

test("idp_4_11 another own passkey is made beside the console, which sees that it exists", async ({ page, open, context }) => {
  const server = await start(open, "/account/passkey");
  const register = page.getByRole("link", { name: say("passkey.register"), exact: true });
  // A link that a person presses: a browser refuses the tab that a script opens.
  await expect(register).toHaveAttribute("target", "_blank");
  await expect(register).toHaveAttribute("rel", "noopener");
  const [beside] = await Promise.all([context.waitForEvent("page"), register.click()]);
  await expect(beside).toHaveURL(/\/account\/passkey\/new$/);
  await expect(page).toHaveURL(/\/account\/passkey$/);
  await expect(page.getByText(say("passkey.waiting"))).toBeVisible();
  server.change("getOwnPasskeys", (own) => own.passkeys.push(example("getPeople").people[1].passkeys[1]));
  await expect(page.getByText(say("passkey.registered"))).toBeVisible({ timeout: 10_000 });
});

test("bkp_1_8 another folder and fewer backups are asked, with what happens to those that are there", async ({ page, open }) => {
  const server = await start(open, "/backups/settings");
  await page.getByRole("radio", { name: "0", exact: true }).check({ force: true });
  await button(page, "app.save-changes").click();
  await expect(page.getByRole("dialog")).toContainText(/ 4 copias /);
  expect(server.requests("countDeletedBackups").at(-1).query).toEqual({ daily: "7", weekly: "0" });
  await page.keyboard.press("Escape");
  await page.getByRole("radio", { name: "4", exact: true }).check({ force: true });
  await page.getByRole("radio", { name: new RegExp(say("folder.other")) }).check();
  await button(page, "app.save-changes").click();
  await expect(page.getByText(say("folder.path-empty"))).toBeVisible();
  await field(page, "folder.path").fill("\\\\servidor\\copias");
  await button(page, "app.save-changes").click();
  await expect(page.getByRole("dialog")).toContainText(say("keep.folder-effect"));
  await dialogGo(page, "keep.folder-go");
  await expect(page.locator(".toast")).toContainText(say("keep.folder-done"));
  expect(bodies(server, "changeBackupSettings")).toEqual([{ folder: "\\\\servidor\\copias", daily: 7, weekly: 4 }]);
});

test("bkp_4_2 the seals go to a folder or nowhere only after the effect is said", async ({ page, open }) => {
  const server = await start(open, "/backups/seals");
  for (const [choice, effect, go, body] of [
    ["seals.folder", "seals.folder-effect", "app.save-change", { choice: "folder", folder: "E:\\" }],
    ["console.seals.off", "seals.off-effect", "seals.off-go", { choice: "off", folder: null }],
  ]) {
    await page.goto(`${server.address}/backups/seals`);
    await page.getByRole("radio", { name: new RegExp(say(choice)) }).check();
    await button(page, "app.save-change").click();
    await expect(page.getByRole("dialog")).toContainText(say(effect));
    await dialogGo(page, go);
    await expect.poll(() => bodies(server, "chooseSeals").at(-1)).toEqual(body);
  }
});

test("prc_3_2 a pause heads the first screen, is no fault, and is resumed from there", async ({ page, open }) => {
  const server = await start(open, "/pause");
  server.answer("pauseOrnis", () => void server.change("getInstallation", (home) => {
    home.paused = { since: "2026-12-23T10:44:00-04:00", started_by: { name: "Mariana Rojas", you: true } };
    for (const service of home.services.slice(0, 2)) service.state = "paused";
  }));
  await button(page, "pause.go").click();
  await expect(title(page)).toHaveText(say("console.home.paused"));
  await expect(page.getByText(say("home.works"))).toHaveCount(0);
  server.slow("resumeOrnis", 700);
  server.answer("resumeOrnis", () => void server.answer("getInstallation", example("getInstallation")));
  await button(page, "pause.resume").click();
  await expect(button(page, "pause.resuming")).toBeVisible();
  await expect(title(page)).toHaveText(say("home.works"));
  await expect(page.locator(".toast")).toContainText(say("pause.resumed"));
});

test("bkp_2_11 a severe notice that only a person can settle is marked as reviewed", async ({ page, open }) => {
  const notice = { notice: "1".repeat(32), text: "notice.recovery-key-changed", parameters: {}, severity: "severe", place: "backups", count: 1, refusable: false, reviewable: true };
  const server = await start(open, "/", (one) => one.change("getInstallation", ({ notices }) => notices.push(notice)));
  server.answer("answerNotice", () => void server.change("getInstallation", (home) => (home.notices = [])));
  await button(page, "console.record.review").click();
  await expect(title(page)).toHaveText(say("home.works"));
  expect(bodies(server, "answerNotice")).toEqual([{ answer: "reviewed" }]);
});

test("exp_1_4 every question of these pages has an answer already chosen, and a way back", async ({ page, open }) => {
  for (const name of ["invite", "change-role", "backup-settings", "seals", "restore-files", "restore-3"]) {
    await open(name);
    const groups = await page.evaluate(() => {
      const radios = [...document.querySelectorAll("main input[type=radio]")];
      return [...new Set(radios.map((one) => one.name))].map((group) => radios.filter((one) => one.name === group && one.checked).length);
    });
    expect(groups.every((chosen) => chosen === 1), name).toBe(true);
    await expect(page.locator(".back"), name).toBeVisible();
  }
});

test("prc_4_3 a date never ends its line after a hyphen", async ({ page, open }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  for (const name of ["backups-empty", "backups", "address", "record", "restore-2", "pending", "task-finished"]) {
    await open(name);
    const broken = await page.evaluate(() => {
      const found = [];
      const walker = document.createTreeWalker(document.querySelector("main"), NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        for (const { index, 0: date } of walker.currentNode.data.matchAll(/\d{4}-\u2060?\d{2}-\u2060?\d{2}(?!\d)/g)) {
          const range = document.createRange();
          range.setStart(walker.currentNode, index);
          range.setEnd(walker.currentNode, index + date.length);
          if (new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size !== 1) found.push(date);
        }
      }
      return found;
    });
    expect(broken, name).toEqual([]);
  }
  await open("backups-empty");
  await expect(page.getByRole("main")).toContainText(whole("2026-12-24"));
});

for (const width of [320, 390, 768, 1280]) {
  for (const language of ["es", "en"]) {
    test(`exp_7_6 the shape of the first screen is as high as the page at ${width} px in ${language}`, async ({ page, open }) => {
      await page.setViewportSize({ width, height: 844 });
      const server = await new InventedServer().start();
      let answer;
      server.answer("getInstallation", example("getInstallation"));
      const held = new Promise((resolve) => (answer = resolve));
      await page.route("**/api/1/installation", async (route) => {
        await held;
        await route.continue();
      });
      const parts = () => page.evaluate(() => [".home", ".band", ".state-of", ".figures", ".cards", "nav .rows"].map((one) => document.querySelector(one).getBoundingClientRect().height));
      const opened = open({ server, path: "/" }, { language });
      await page.waitForFunction(() => document.querySelector(".waiting .home") !== null && document.documentElement.lang !== "");
      await page.evaluate(() => Promise.all([...document.fonts].map((face) => face.load())));
      const before = await parts();
      answer();
      await opened;
      const after = await parts();
      before.forEach((height, index) => expect(Math.abs(height - after[index])).toBeLessThan(1));
    });
  }
}
