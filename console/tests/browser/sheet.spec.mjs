// The camera, the secrets, the movement and the logo (BKP-5.1, ENG-1.15, EXP-7.6, EXP-7.7).
import { encodeQR } from "qr";
import { readFromRepository } from "../../scripts/files.mjs";
import { example } from "../server/invented.mjs";
import { ELENA, NEW_CODE, SHEET } from "../server/story-tasks.mjs";
import { expect, InventedServer, say, test, THEMES } from "./support.mjs";

const button = (page, key) => page.getByRole("button", { name: say(key), exact: true });
const FULL = `ORNIS1:${SHEET.key}:${SHEET.code.replaceAll(":", "")}`;
const CODE_ALONE = `ORNIS1::${NEW_CODE.fingerprint.replaceAll(":", "")}`;
const rowsOf = (text) => encodeQR(text, "raw", { ecc: "medium", border: 4 }).map((row) => row.map(Number));

/** In the place of the camera: a picture that the test draws and changes, turned a little and with a dim light. */
async function withCamera(page, first, turn = 0) {
  await page.addInitScript(({ rows, turn: angle }) => {
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [1280, 720];
    const paint = (code) => {
      const context = canvas.getContext("2d");
      context.setTransform(1, 0, 0, 1, 0, 0);
      context.fillStyle = "rgb(150 145 135)";
      context.fillRect(0, 0, 1280, 720);
      if (code === null) return;
      const side = 560 / code.length;
      context.translate(640, 360);
      context.rotate(angle);
      context.translate(-280, -280);
      code.forEach((row, y) => row.forEach((dark, x) => {
        context.fillStyle = dark ? "rgb(45 45 50)" : "rgb(205 200 190)";
        context.fillRect(x * side, y * side, side + 0.5, side + 0.5);
      }));
    };
    let shown = rows;
    globalThis.showCode = (code) => (shown = code);
    globalThis.tracks = [];
    // Drawn again and again, as the picture of a camera comes.
    setInterval(() => paint(shown), 50);
    Object.defineProperty(navigator, "mediaDevices", { configurable: true, value: {
      getUserMedia: async (asked) => {
        globalThis.asked = asked;
        const stream = canvas.captureStream(20);
        globalThis.tracks.push(...stream.getTracks());
        return stream;
      },
    } });
  }, { rows: first === null ? null : rowsOf(first), turn });
}

async function start(open, path, prepare = () => undefined) {
  const server = await new InventedServer().start();
  prepare(server);
  await open({ server, path });
  return server;
}
const states = (page) => page.evaluate(() => globalThis.tracks.map((track) => track.readyState));

for (const [how, turn] of [["straight", 0], ["turned", 0.14]]) {
  test(`bkp_5_1 case_2b the sheet read by the camera, ${how}: both fields are filled in and the camera stops`, async ({ page, open }) => {
    await withCamera(page, "https://example.com/of-another-product", turn);
    const server = await start(open, "/restore");
    expect(await page.evaluate(() => globalThis.asked)).toBeUndefined();
    const before = server.heard.length;
    await button(page, "restore.scan").click();
    await expect(page.locator("video")).toBeVisible();
    await expect.poll(() => page.evaluate(() => globalThis.asked)).toMatchObject({ audio: false });
    // The code of another product is ignored: the camera goes on.
    await page.waitForTimeout(700);
    await expect(page.locator("video")).toBeVisible();
    await page.evaluate((rows) => globalThis.showCode(rows), rowsOf(FULL));
    await expect(page.getByText(say("restore.scanned")).first()).toBeVisible();
    await expect(page.getByLabel(say("restore.key"), { exact: true })).toHaveValue(SHEET.key.match(/.{1,4}/g).join(" "));
    await expect(page.getByLabel(say("restore.code"), { exact: true })).toHaveValue(SHEET.code);
    await expect(page.locator("video")).toHaveCount(0);
    expect(await states(page)).toEqual(["ended"]);
    // No picture leaves the page.
    expect(server.heard.slice(before).filter((one) => !one.startsWith("GET"))).toEqual([]);
  });
}

for (const [order, first, second] of [["the new one first", CODE_ALONE, FULL], ["the earlier one first", FULL, CODE_ALONE]]) {
  test(`bkp_2_6 case_14c the sheet of a new check code and the earlier sheet, ${order}: the key of this and the code of that`, async ({ page, open }) => {
    await withCamera(page, first);
    await start(open, "/restore");
    await button(page, "restore.scan").click();
    if (first === CODE_ALONE) await expect(page.getByText(say("restore.code-only-read"))).toBeVisible();
    await expect(page.getByLabel(say("restore.code"), { exact: true })).not.toHaveValue("");
    await page.evaluate((rows) => globalThis.showCode(rows), rowsOf(second));
    await button(page, first === FULL ? "restore.scanned" : "restore.scan").click();
    await expect(page.locator("video")).toHaveCount(0);
    await expect(page.getByLabel(say("restore.key"), { exact: true })).toHaveValue(/^AGE-/);
    await expect(page.getByLabel(say("restore.code"), { exact: true })).toHaveValue(NEW_CODE.fingerprint);
  });
}

test("bkp_5_1 the camera stops when the person says so, and when the page closes", async ({ page, open }) => {
  await withCamera(page, null);
  await start(open, "/keys");
  await button(page, "restore.scan").click();
  await expect.poll(() => states(page)).toEqual(["live"]);
  await button(page, "restore.camera-stop").click();
  await expect.poll(() => states(page)).toEqual(["ended"]);
  await button(page, "restore.scan").click();
  await expect.poll(() => states(page)).toEqual(["ended", "live"]);
  await page.locator(".back").click();
  await expect.poll(() => states(page)).toEqual(["ended", "ended"]);
});

test("bkp_5_1 a browser that never says that the picture began does not stop the reading", async ({ page, open }) => {
  await withCamera(page, FULL);
  await page.addInitScript(() => {
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      play.call(this).catch(() => undefined);
      return new Promise(() => undefined);
    };
  });
  await start(open, "/restore");
  await button(page, "restore.scan").click();
  await expect(page.getByText(say("restore.scanned")).first()).toBeVisible();
  await expect(page.locator("video")).toHaveCount(0);
});

test("bkp_5_1 a camera without a picture ends by itself: the page says so, and offers to scan again and to type", async ({ page, open }) => {
  await withCamera(page, FULL);
  await page.addInitScript(() => {
    const { getUserMedia } = navigator.mediaDevices;
    let times = 0;
    // The first camera never gives a picture.
    navigator.mediaDevices.getUserMedia = async (asked) => {
      times += 1;
      if (times > 1) return getUserMedia(asked);
      const stream = document.createElement("canvas").captureStream(0);
      globalThis.tracks.push(...stream.getTracks());
      return stream;
    };
  });
  await start(open, "/restore");
  await button(page, "restore.scan").click();
  await expect(page.getByText(say("restore.camera-absent"))).toBeVisible({ timeout: 20_000 });
  expect(await states(page)).toEqual(["ended"]);
  await expect(page.getByLabel(say("restore.key"), { exact: true })).toBeVisible();
  await button(page, "restore.scan").click();
  await expect(page.getByText(say("restore.scanned")).first()).toBeVisible();
});

for (const [name, why] of [["NotAllowedError", "restore.camera-refused"], ["NotFoundError", "restore.camera-absent"]]) {
  test(`bkp_5_1 case_2b with ${name} the page says so, and typing works`, async ({ page, open }) => {
    await page.addInitScript((failure) => Object.defineProperty(navigator, "mediaDevices", { configurable: true, value: { getUserMedia: () => Promise.reject(new DOMException("", failure)) } }), name);
    await start(open, "/restore");
    await button(page, "restore.scan").click();
    await expect(page.getByText(say(why))).toBeVisible();
    await page.getByLabel(say("restore.key"), { exact: true }).fill(SHEET.key);
    await expect(page.locator(".valid")).toHaveCount(1);
  });
}

test("eng_1_15 bkp_2_2 a key, a check code and a link are never in an address, a log or the storage of the browser", async ({ page, open, context }) => {
  const link = example("invitePerson").link;
  const key = example("makeRecoveryKey").groups.join("");
  const [addresses, logs, elsewhere] = [[], [], []];
  page.on("request", (request) => {
    addresses.push(request.url());
    // Only the body of the order that needs it holds a key, and the console never sends a link.
    if (/AGE-SECRET|link#/.test(request.postData() ?? "")) elsewhere.push(new URL(request.url()).pathname);
  });
  page.on("console", (message) => logs.push(message.text()));
  const kept = () => page.evaluate(async () => {
    const databases = (await indexedDB.databases?.()) ?? [];
    return JSON.stringify([{ ...localStorage }, { ...sessionStorage }, databases, document.cookie, history.state, location.href, document.title, globalThis.name]);
  });
  const seen = [];
  const server = await start(open, "/restore");
  const type = (label, text) => page.getByLabel(say(label), { exact: true }).fill(text);
  await type("restore.key", SHEET.key);
  await type("restore.code", SHEET.code);
  await button(page, "app.next").click();
  await expect.poll(() => server.requests("checkBackupFile").length).toBe(1);
  seen.push(await kept());
  await page.goto(`${server.address}/keys`);
  await type("sheet.key", SHEET.key);
  await button(page, "keys.go").click();
  await page.getByRole("dialog").getByRole("button", { name: say("keys.go") }).click();
  await expect(page).toHaveURL(/tasks/);
  seen.push(await kept());
  await page.goto(`${server.address}/keys/recovery`);
  await type("sheet.key", SHEET.key);
  await button(page, "recovery-key.create").click();
  await page.getByRole("dialog").getByRole("button", { name: say("recovery-key.create") }).click();
  await button(page, "recovery-key.show").click();
  await button(page, "keys.print-sheet").click();
  await expect(page.locator(".paper")).toContainText(key.slice(0, 4));
  seen.push(await kept());
  await page.goto(`${server.address}/people/${ELENA}`);
  await button(page, "pending.again").click();
  await page.locator(".option").nth(1).click();
  await expect(page.locator(".sheet")).toContainText("EXAMPLE");
  seen.push(await kept());
  const all = [...addresses, ...logs, ...seen].join("\n");
  for (const secret of [SHEET.key, key, link.split("#")[1], SHEET.code, encodeURIComponent(SHEET.code)]) expect(all).not.toContain(secret);
  expect(elsewhere).toEqual(["/api/1/restore/check", "/api/1/keys/rotation", "/api/1/keys/recovery"]);
  expect((await context.storageState()).origins).toEqual([]);
});

/** What each animation of the page changes, without those that the browser makes of a whole page. */
const watchMotion = (page) => page.addInitScript(() => {
  globalThis.moved = [];
  globalThis.shifted = 0;
  const known = new WeakSet();
  const look = () => {
    for (const animation of document.getAnimations?.() ?? []) {
      if (known.has(animation) || animation.effect?.pseudoElement?.startsWith("::view-transition")) continue;
      known.add(animation);
      const names = animation.effect.getKeyframes().flatMap((frame) => Object.keys(frame));
      const { duration } = animation.effect.getComputedTiming();
      // A transition that turns back in the middle lasts less than its style says: what the style says is what counts.
      const said = animation instanceof CSSTransition ? getComputedStyle(animation.effect.target, animation.effect.pseudoElement).transitionDuration.split(", ").map((one) => parseFloat(one) * (one.endsWith("ms") ? 1 : 1000)) : [duration];
      globalThis.moved.push({ of: animation.effect.target?.className ?? "", names: [...new Set(names)].filter((name) => !["offset", "easing", "composite", "computedOffset"].includes(name)), duration, said });
    }
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
  if (PerformanceObserver.supportedEntryTypes?.includes("layout-shift")) {
    new PerformanceObserver((list) => list.getEntries().forEach((one) => (globalThis.shifted += one.hadRecentInput ? 0 : one.value))).observe({ type: "layout-shift", buffered: true });
  }
});

/** The pointer passes over a button, whose color turns back in the middle of its change. */
async function passOver(page) {
  await button(page, "people.lost").hover();
  await page.waitForTimeout(50);
  await page.mouse.move(0, 0);
}

/** The presses that move each kind of thing: a page, a tab, a step, a dialog, a row that goes, a check. */
const PRESSES = {
  "device-android": [(page) => page.locator(".option").nth(1).click()],
  people: [(page) => page.locator("a.row").nth(2).click()],
  "change-role": [passOver, (page) => button(page, "people.lost").click(), (page) => button(page, "app.cancel").click()],
  "rotate-recovery-key": [(page) => button(page, "recovery-key.show").click(), (page) => button(page, "keys.kept").click()],
  "restore-1": [(page) => button(page, "restore.file-other").click(), (page) => page.getByLabel(say("restore.key"), { exact: true }).fill(SHEET.key)],
  "restore-3": [(page) => page.getByRole("checkbox").first().click()],
  seals: [(page) => page.getByRole("radio").nth(1).click()],
};

for (const [name, presses] of Object.entries(PRESSES)) {
  test(`exp_7_6 case_10 ${name} moves only its opacity and its place, with the durations of the tokens`, async ({ page, open }) => {
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await watchMotion(page);
    await open(name);
    for (const press of presses) {
      await press(page);
      await page.waitForTimeout(250);
    }
    const [moved, shifted] = await page.evaluate(() => [globalThis.moved, globalThis.shifted]);
    expect(moved.length).toBeGreaterThan(0);
    // A color that changes under the hand moves nothing and lays out nothing.
    const allowed = ["opacity", "transform", "translate", "backgroundColor", "borderColor", "borderTopColor", "borderRightColor", "borderBottomColor", "borderLeftColor"];
    expect(moved.flatMap(({ names }) => names).filter((one) => !allowed.includes(one))).toEqual([]);
    for (const { duration, said, of } of moved) {
      for (const one of said) expect([0, 120, 200, 320, 960], `${of}`).toContain(Math.round(one));
      expect(duration, `${of}`).toBeLessThanOrEqual(Math.max(...said) + 1);
    }
    expect(shifted).toBeLessThanOrEqual(0.02);
  });

  test(`exp_7_6 case_10 ${name} changes in its place with reduced motion, and nothing is missing`, async ({ page, open }) => {
    await watchMotion(page);
    await open(name);
    for (const press of presses) await press(page);
    expect((await page.evaluate(() => globalThis.moved)).filter(({ names, duration }) => duration > 0 && names.some((one) => ["transform", "translate"].includes(one)))).toEqual([]);
    expect(await page.locator(".arrives").evaluateAll((all) => all.every((one) => getComputedStyle(one).opacity === "1"))).toBe(true);
  });
}

test("exp_7_6 case_10 a press in the middle of a movement acts at once", async ({ page, open }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await open("invitation");
  const options = page.locator(".option input");
  await options.nth(1).click({ force: true });
  await options.nth(0).click({ force: true });
  await expect(page.locator(".qr")).toHaveCount(1);
  await expect(page.locator(".sheet")).toHaveCount(0);
  await open("people");
  await page.locator("a.row").first().click();
  await page.locator(".back").click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(say("people.title"));
});

const SHAPES = { small: "ornis-mark-small", large: "ornis-mark" };
for (const [theme, media] of [...Object.entries(THEMES), ["forced colors", { forcedColors: "active" }]]) {
  test(`exp_7_7 case_11 the logo of each size in ${theme}: its drawing, once, and "Ornis" said once`, async ({ page, open }) => {
    await page.emulateMedia(media);
    for (const [state, size, side] of [["services", "small", 24], ["not-administrator", "large", 48]]) {
      await open(state);
      const drawn = page.locator(`.logo.${size} > *`).filter({ visible: true });
      await expect(drawn).toHaveCount(1);
      const box = await drawn.boundingBox();
      expect([box.width, box.height]).toEqual([side, side]);
      if (/^high|^forced/.test(theme)) {
        // One ink, that of the text beside it.
        const inks = await drawn.evaluate((svg) => [getComputedStyle(svg.querySelector("path")).fill, getComputedStyle(svg.closest(".brand")).color]);
        expect(inks[0]).toBe(inks[1]);
        const file = readFromRepository(`spec/behavior/brand/ornis-mark-ink${size === "small" ? "-small" : ""}.svg`);
        for (const path of await drawn.locator("path").all()) expect(file).toContain(`d="${await path.getAttribute("d")}"`);
      } else {
        const file = `${SHAPES[size]}${theme === "dark" ? "-dark" : ""}.svg`;
        const served = await drawn.evaluate(async (image) => (await fetch(image.src)).text());
        expect(served).toBe(readFromRepository(`spec/behavior/brand/${file}`));
      }
      await expect(page.locator(".brand").first()).toHaveAccessibleName(state === "services" ? "Ornis" : "");
      expect(await page.locator(".brand").first().innerText()).toBe("Ornis");
    }
  });
}

test("exp_7_7 the theme changes the logo without a reload, and the tab of the browser has the bird", async ({ page, open }) => {
  const server = await open("services");
  const visible = () => page.locator(".logo > *").filter({ visible: true }).getAttribute("class");
  expect(await visible()).toBe("on-light");
  await page.emulateMedia({ colorScheme: "dark" });
  await expect.poll(visible).toBe("on-dark");
  const icon = await page.locator("link[rel=icon]").getAttribute("href");
  const served = await page.evaluate(async (path) => (await fetch(path)).text(), icon);
  expect(served).toBe(readFromRepository("spec/behavior/brand/ornis-favicon.svg"));
  expect(server.heard.some((one) => one.includes("ornis-mark-small"))).toBe(true);
});
