// Every operation of the document, done by a person in a real browser with the real server, its gate and its doors (ADM-1.4, ARC-3.2).
// A walk says which operations are its own, and the last test that they are all of them.
import { say } from "../browser/support.mjs";
import { enter, expect, test } from "./support.mjs";
import { EVERY, Walk } from "./walk.mjs";

const WALKS = {
  first: [
    "getInstallation", "answerNotice", "reopenNotice", "getServices", "startService", "getBackups", "startBackup", "getAddress", "getRecord", "reviewRecord",
    "getVersions", "getDiagnosticReport", "getTask", "watchTask", "getOrder", "pauseOrnis", "resumeOrnis", "reviewAdministrators",
    "setLanguage", "getSession", "signOut", "leaveProvider", "signIn", "signedIn",
  ],
  passkey: ["getOwnPasskeys", "openOwnPasskey"],
  people: [
    "getPeople", "invitePerson", "getLinkState", "inviteAgain", "cancelInvitation", "changeRole", "giveRegistrationLink", "confirmAdministrator", "deactivatePerson",
    "activatePerson", "removePasskey", "removePerson", "confirm", "takeConfirmed",
  ],
  copies: ["getBackupSettings", "countDeletedBackups", "changeBackupSettings", "getSeals", "chooseSeals", "uninstall"],
  keys: ["getKeys", "rotateKeys", "keepCheckCode", "makeRecoveryKey", "confirmRecoveryKey", "forgetRecoveryKey"],
  restore: ["getRestoreFiles", "checkBackupFile", "getRestore", "forgetBackupFile", "startRestore", "undoRestore", "deleteArchive"],
  answers: ["confirmRestoredPeople", "nameRestoredAdministrator"],
  creation: ["createRestoredAdministrator", "openRestoredAdministrator"],
  opening: ["openToDevices"],
  names: ["getNames", "showNames"],
};

/** The walk `name` of Eva, who signs in first; at its end it did each operation that is its own. */
async function walk(name, { page, network }, steps) {
  // The page after a sign-in goes on at once and cancels the typefaces that it was asking for. The network of this WebKit then ends at
  // times with every connection that it has, also those of other names, and no page loads any more. `server.spec.mjs` asks the real
  // server for them in the three engines, and here the other two do.
  if (page.context().browser().browserType().name() === "webkit") await page.route("**/*.woff2", (route) => route.abort());
  await enter(page, network);
  const walked = new Walk(page, network);
  await steps(walked);
  expect(WALKS[name].filter((operation) => !walked.done.has(operation))).toEqual([]);
}

test("arc_3_2 exp_1_2 the walks do every operation of the document", () => {
  const walked = Object.values(WALKS).flat();
  expect(walked.toSorted()).toEqual(EVERY.toSorted());
});

test("arc_3_2 adm_1_4 the services, the record, the pause and the session reach their doors", async ({ page, network }) => {
  test.slow();
  await walk("first", { page, network }, async (walked) => {
    for (const name of ["getSession", "getInstallation", "getServices", "getBackups", "getAddress", "getVersions", "getDiagnosticReport"]) await walked.read(name);
    await walked.ask("notice");
    const { notice } = (await walked.read("getInstallation")).notices.find(({ text }) => text === "notice.backup-room-low");
    await walked.give("answerNotice", { path: { notice }, body: { answer: "closed" } });
    await walked.give("reopenNotice", { path: { notice } });
    const { head } = await walked.read("getRecord");
    await walked.give("reviewRecord", { body: { head } });
    await walked.give("reviewAdministrators");

    await walked.ask("down", { module: "ceyx" });
    await walked.ended((await walked.give("startService", { path: { service: "ceyx" } })).task);
    const { task } = await walked.give("startBackup");
    expect((await walked.read("getOrder", { path: { order: walked.order } })).task?.task ?? task).toBe(task);
    await walked.watch(task);
    await walked.ended(task);
    await walked.give("pauseOrnis");
    await walked.give("resumeOrnis");

    await walked.give("setLanguage", { body: { language: "en" } });
    await walked.give("signOut");
    await page.goto(`${network.origin}/sign-out`);
    await enter(page, network);
    for (const name of ["leaveProvider", "signIn", "signedIn"]) walked.done.add(name);
  });
});

// Apart from the walk that signs out and in again: in a page that already showed one of the provider, the driver of WebKit ends with an
// error of its own (`assert` in `wkPage`) when the sign-in goes to the provider and back.
test("arc_3_2 adm_5_1 a person makes its own second passkey at the provider", async ({ page, network }) => {
  await walk("passkey", { page, network }, async (walked) => {
    await walked.read("getOwnPasskeys");
    await walked.ask("advance", { seconds: 2 });
    await page.goto(`${network.origin}/account/passkey/new`);
    await expect(page).toHaveTitle("provider");
    expect(network.visited.at(-1)).toContain("/signup/add-passkey");
    await walked.ask("passkey", { person: "eva" });
    await page.goto(`${network.origin}/account/passkey`);
    expect((await walked.read("getOwnPasskeys")).passkeys).toHaveLength(2);
    walked.done.add("openOwnPasskey");
  });
});

test.describe("an office", () => {
  test.use({ installation: "office" });
  test("arc_3_2 adm_1_8 the people reach their doors, and a link is given once", async ({ page, network }) => {
    test.slow();
    await walk("people", { page, network }, async (walked) => {
      const state = async (person) => (await walked.read("getPeople")).people.find((one) => one.person === person)?.state;
      const invited = await walked.give("invitePerson", { body: { name: "Elena Paz", mail: null, role: "author", auditor: false } });
      const elena = { path: { person: invited.person } };
      expect((await walked.read("getLinkState", elena)).state).toBe("waiting");
      const again = await walked.give("inviteAgain", elena);
      expect(again.link).not.toBe(invited.link);
      await walked.give("cancelInvitation", elena);

      const lucia = { path: { person: "lucia" } };
      await walked.give("changeRole", { ...lucia, body: { role: "author", auditor: false } });
      await walked.give("deactivatePerson", lucia);
      expect(await state("lucia")).toBe("deactivated");
      await walked.give("activatePerson", lucia);
      const { passkeys } = (await walked.read("getPeople")).people.find(({ person }) => person === "lucia");
      await walked.give("removePasskey", { path: { person: "lucia", passkey: passkeys[0].passkey } });
      await walked.give("removePerson", lucia);
      expect(await state("lucia")).toBeUndefined();

      const leo = { path: { person: "leo" } };
      const { link } = await walked.confirm("giveRegistrationLink", leo);
      expect(link.person).toBe("leo");
      await walked.ask("arrive", { link: link.link, person: "leo" });
      expect(await state("leo")).toBe("waits");
      await walked.confirm("confirmAdministrator", leo);
      expect(await state("leo")).toBe("active");
      // What is given once is not in the address, nor in the page that is opened again.
      await page.reload();
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      expect(await page.content()).not.toContain(link.link.split("#").at(-1));
    });
  });
});

test.describe("an office whose names a device does not find", () => {
  test.use({ installation: "office" });
  test("arc_3_2 net_2_6 the assistant of names reaches its doors, and its pages see a device arrive", async ({ page, network }) => {
    await walk("names", { page, network }, async (walked) => {
      const { address, names, lines } = await walked.read("getNames");
      expect(address).toBe("192.168.1.20");
      await walked.give("showNames", { body: { address } });
      await page.goto(`${network.origin}/address/names/router`);
      for (const name of names) await expect(page.getByText(name, { exact: true })).toBeVisible();
      await page.goto(`${network.origin}/address/names/computer`);
      await expect(page.locator(".command")).toHaveText(lines.windows);
      await walked.ask("advance", { seconds: 5 });
      await walked.ask("device");
      await expect(page.getByText(say("devices.arrived"))).toBeVisible({ timeout: 10_000 });
    });
  });
});

test("arc_3_2 bkp_1_8 the settings of the backups and the seals reach their doors", async ({ page, network }) => {
  await walk("copies", { page, network }, async (walked) => {
    await walked.backUp();
    const other = await walked.ask("connect");
    await walked.read("getBackupSettings");
    await walked.read("countDeletedBackups", { query: { daily: 1, weekly: 0 } });
    await walked.confirm("changeBackupSettings", { body: { folder: other, daily: 7, weekly: 4 } });
    expect((await walked.read("getBackupSettings")).in_use).toBe(other);
    await walked.confirm("chooseSeals", { body: { choice: "folder", folder: other } });
    expect((await walked.read("getSeals")).choice).toBe("folder");
    await walked.ended(await walked.confirm("uninstall"));
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("uninstall.last-step.title"));
    await expect(page.getByText(say("uninstall.last-step.why"))).toBeVisible();
  });
});

test("arc_3_2 bkp_2_11 the keys reach their doors, and the recovery key is given once", async ({ page, network }) => {
  test.slow();
  await walk("keys", { page, network }, async (walked) => {
    let { recovery } = await walked.ask("sheet");
    for (const end of ["forgetRecoveryKey", "confirmRecoveryKey"]) {
      const { recovery_key: key } = await walked.confirm("makeRecoveryKey", { body: { recovery } });
      if (end === "forgetRecoveryKey") await walked.give(end);
      else {
        await walked.give(end, { body: { group: key.groups[key.asked - 1] } });
        recovery = key.groups.join(" ");
      }
      await page.reload();
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      expect(await page.content()).not.toContain(key.groups.slice(0, 3).join(" "));
    }
    await walked.ended(await walked.confirm("rotateKeys", { body: { recovery, with_root: false } }));
    const { new_code: code } = await walked.read("getKeys");
    await walked.give("keepCheckCode", { body: { fingerprint: code.fingerprint } });
    expect((await walked.read("getKeys")).new_code).toBeNull();
  });
});

test("arc_3_2 bkp_5_2 bkp_5_5 a restore and its undo go on between two starts, and their page follows them", async ({ page, network }) => {
  test.slow();
  await walk("restore", { page, network }, async (walked) => {
    const file = await walked.backUp();
    await walked.ask("advance", { seconds: 60 });
    await walked.check(file);
    await walked.give("forgetBackupFile");
    expect((await walked.read("getRestore")).checked).toBeNull();
    await walked.check(file);
    const orders = { startRestore: { file: file.file, without: null }, undoRestore: { recovery: null, check_code: null, without: null } };
    for (const [name, body] of Object.entries(orders)) {
      const task = await walked.confirm(name, { body });
      await walked.ask("restore");
      await walked.ask("restored");
      await walked.ended(task);
      await walked.ask("advance", { seconds: 60 });
    }
    // The archive of each of the two is there. Without the last one nothing is undone: the earlier one is a backup (BKP-5.5).
    const offered = async () => (await walked.read("getRestore")).undo?.file;
    const last = await offered();
    expect(last).toBeDefined();
    await walked.confirm("deleteArchive");
    expect(await offered()).toBeUndefined();
    const { files } = await walked.read("getRestoreFiles");
    expect(files.filter(({ kind, file }) => kind === "archive" && file !== last)).toHaveLength(1);
  });
});

test.describe("an installation without a record", () => {
  test.use({ installation: "bare" });

  /** Orders a restore that asks who goes on signing in, and takes every administrator off. */
  async function takeEverybodyOff(walked) {
    await walked.check(await walked.backUp());
    const { files } = await walked.read("getRestoreFiles");
    const task = await walked.confirm("startRestore", { body: { file: files[0].file, without: null } });
    await walked.ask("restore");
    const asks = (about) => expect.poll(async () => (await walked.read("getRestore")).question?.about, { timeout: 20_000 }).toBe(about);
    await asks("people");
    await walked.give("confirmRestoredPeople", { body: { deactivated: ["eva"] } });
    await asks("administrator");
    return task;
  }

  test("arc_3_2 bkp_5_6 the restore asks who goes on signing in, and for an administrator", async ({ page, network }) => {
    test.slow();
    await walk("answers", { page, network }, async (walked) => {
      const task = await takeEverybodyOff(walked);
      await walked.give("nameRestoredAdministrator", { body: { person: "lucia" } });
      await walked.ask("restored");
      await enter(page, network, "lucia");
      await walked.ended(task);
    });
  });

  test("arc_3_2 bkp_5_6 or for a new one, whose page opens once", async ({ page, network }) => {
    test.slow();
    await walk("creation", { page, network }, async (walked) => {
      await takeEverybodyOff(walked);
      await walked.give("createRestoredAdministrator", { body: { name: "Noa" } });
      const before = network.visited.length;
      await page.goto(`${network.origin}/restore/administrator`);
      await expect(page).toHaveTitle("provider");
      walked.done.add("openRestoredAdministrator");
      await page.goto(`${network.origin}/restore/administrator`);
      await expect(page).toHaveURL(`${network.origin}/`);
      const visited = network.visited.slice(before);
      expect(visited).toHaveLength(1);
      await walked.ask("register", { page: visited[0] });
      await walked.ask("restored");
    });
  });
});

test("arc_3_2 net_2_4 the opening to other devices is asked of the program", async ({ page, network }) => {
  await walk("opening", { page, network }, async (walked) => {
    const task = await walked.confirm("openToDevices");
    expect((await walked.read("getTask", { path: { task } })).kind).toBe("devices");
  });
});

const button = (page, key) => page.getByRole("button", { name: say(key), exact: true });
const title = (page) => page.getByRole("heading", { level: 1 });

test.describe("the pages of an office", () => {
  test.use({ installation: "office" });
  test("acs_6_2 a person invites somebody with the pages, and the link is shown once", async ({ page, network }) => {
    await enter(page, network);
    await page.goto(`${network.origin}/people/invite`);
    await page.getByLabel(say("field.name"), { exact: true }).fill("Elena Paz");
    await button(page, "invite.go").click();
    await expect(page).toHaveURL(/\/people\/[^/]+\/invitation$/);
    await expect(title(page)).toContainText("Elena Paz");
    await expect(page.locator("main .qr[role=img]")).toBeVisible();
    await page.reload();
    await expect(page.getByText(say("invitation.gone"))).toBeVisible();
  });
});

test("bkp_5_1 adm_1_8 a person restores a backup with the pages, from its sheet to the outcome", async ({ page, network }) => {
  test.slow();
  await enter(page, network);
  await new Walk(page, network).backUp();
  await network.console.ask("advance", { seconds: 60 });
  await page.goto(`${network.origin}/restore`);
  const sheet = await network.console.ask("sheet");
  await page.getByLabel(say("restore.key"), { exact: true }).fill(sheet.recovery);
  await page.getByLabel(say("restore.code"), { exact: true }).fill(sheet.check_code);
  await button(page, "app.next").click();
  await expect(title(page)).toHaveText(say("restore.effect"), { timeout: 20_000 });
  await network.console.ask("advance", { seconds: 2 });
  await button(page, "restore.go").click();
  await expect(page).toHaveURL(/\/tasks\/[0-9a-f]{32}$/);
  await expect(title(page)).toHaveText(say("restore.title.running"));
  await network.console.ask("restore");
  await network.console.ask("restored");
  await expect(title(page)).toHaveText(say("restore.done"), { timeout: 20_000 });
});

test("adm_2_5 every page opens with the data of the real server", async ({ page, network }) => {
  test.slow();
  const refused = [];
  page.on("response", (response) => response.url().includes("/api/1/") && response.status() >= 400 && refused.push(`${response.status()} ${response.url()}`));
  await enter(page, network);
  await new Walk(page, network).backUp();
  const pages = ["services", "address", "address/devices", "address/guide", "backups", "backups/settings", "backups/check-code", "backups/seals", "restore", "record", "versions", "other-tasks"];
  for (const path of [...pages, "other-tasks/report", "keys", "keys/recovery", "pause", "people", "people/invite", "people/lucia", "account/passkey"]) {
    await network.console.ask("advance", { seconds: 60 });
    await page.goto(`${network.origin}/${path}`);
    await expect(page.getByRole("heading", { level: 1 }), path).toBeVisible();
    await expect(page.locator(".waiting"), path).toHaveCount(0);
    await expect(page.getByRole("button", { name: say("app.retry"), exact: true }), path).toHaveCount(0);
  }
  expect(refused).toEqual([]);
});
