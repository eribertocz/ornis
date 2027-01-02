import { describe, expect, test } from "vitest";
import type { Address, Backups, Names, Notice, RecordPage, RestoreFiles, Services, Task, Versions } from "../../generated/interface";
import { whole } from "../../src/logic/shown";
import { addressView, fingerprintGroups, firstDeviceView, NO_DEVICE_AFTER, openProblem, openView } from "../../src/logic/address";
import { AVAILABLE } from "../../src/logic/available";
import { backupsView } from "../../src/logic/backups";
import type { Action } from "../../src/logic/command";
import { questionOf } from "../../src/logic/dialogs";
import { homeView } from "../../src/logic/home";
import { computerSteps, firstSteps, hasArrived, routerSteps, wayBack } from "../../src/logic/names";
import { pageOf, Pages, PATHS } from "../../src/logic/pages";
import { problemView } from "../../src/logic/problem";
import { qrPath } from "../../src/logic/qr";
import { waitingView } from "../../src/logic/placeholder";
import { recordView } from "../../src/logic/record";
import { RecordLog } from "../../src/logic/record-log";
import { latest, offered } from "../../src/logic/restore";
import { servicesView } from "../../src/logic/services";
import { lastStep, lostView, stepViews, taskView } from "../../src/logic/task";
import { themeOf } from "../../src/logic/theme";
import { versionsView } from "../../src/logic/versions";
import { EN, ES, EVERY, example, installation, PRESENT, settle, task, type Mutable } from "./support";

const PRODUCT = new Pages(AVAILABLE);
/** A version whose people, keys and pause are still to come. */
const EARLIER = new Pages(AVAILABLE.filter((path) => !["/people", "/people/invite", "/keys", "/pause"].includes(path)));
const words = (runs: readonly { readonly text: string }[]): string => runs.map((run) => run.text).join("");

function notice(over: Partial<Notice>): Mutable<Notice> {
  return { notice: "1".repeat(32), text: "notice.second-passkey", parameters: {}, severity: "attention", place: "account", count: 1, refusable: true, reviewable: false, ...over };
}

describe("the first screen", () => {
  test("adm_2_1 says that everything works and the last backup, and asks for nothing", () => {
    const view = homeView(installation(), false, PRESENT, EVERY, ES);
    expect([view.state, view.title, view.lead]).toEqual(["ok", "Todo funciona", "Comprobado hace 12 segundos"]);
    expect(view.figures.map((figure) => figure.value)).toEqual(["Hace 8 horas", "Mañana, 02:30", "5", "4 de 4"]);
    expect([view.head, view.solve, view.running, view.notices]).toEqual([null, null, null, []]);
  });

  test("adm_2_1 with the provider of a company nobody says how many persons there are, only where they are", () => {
    const view = homeView({ ...installation(), people: null }, false, PRESENT, EVERY, ES);
    expect(view.figures.map((figure) => figure.name)).not.toContain("Personas");
    expect(view.people?.to).toBe("/people");
  });

  test("adm_2_1 one notice for three nights, with its cause, one button and no way to close it", () => {
    const home = installation();
    home.backups.failure = { nights: 3, cause: "folder_absent" };
    home.notices = [notice({ text: "notice.backup-failed", severity: "severe", place: "backups", count: 3 })];
    const view = homeView(home, false, PRESENT, EVERY, EN);
    expect(view.title).toBe("The backup failed");
    expect(view.lead).toBe("Severe notice. The dashboards go on working normally.");
    expect(view.head?.why).toEqual(["It happened 3 nights in a row: the disk “Copias” (E:) is not connected."]);
    expect(view.head?.step).toBe("connect the disk and make a backup now.");
    expect(view.head?.close).toBeNull();
    expect(view.backups.hint).toBe("Failed 3 nights in a row");
    home.backups.failure = { nights: 2, cause: "space" };
    expect(homeView(home, false, PRESENT, EVERY, EN).head?.why).toEqual(["It happened 2 nights in a row.", "There was not enough room in “Copias” (E:)."]);
    home.backups.failure = { nights: 1, cause: "incomplete" };
    expect(homeView(home, false, PRESENT, EVERY, EN).head?.why).toEqual(["A part of the backup did not pass its check."]);
  });

  test("adm_2_1 a severe notice while the dashboards are down does not say that they work", () => {
    const home = installation();
    const [ceyx] = home.services;
    if (ceyx !== undefined) ceyx.state = "down";
    expect(homeView(home, false, PRESENT, EVERY, EN).title).toBe("One service does not answer");
    home.notices = [notice({ text: "notice.clock-moved", severity: "severe", place: "clock" })];
    expect(homeView(home, false, PRESENT, EVERY, EN).lead).toBe("Severe notice.");
  });

  test("adm_2_7 with several severe notices the first takes the head and the others follow", () => {
    const home = installation();
    home.notices = [
      notice({ notice: "a".repeat(32), text: "notice.no-administrator", severity: "severe", place: "people" }),
      notice({ notice: "b".repeat(32), text: "notice.port-taken", severity: "severe", place: "address", parameters: { port: "443" } }),
      notice({ notice: "c".repeat(32) }),
    ];
    const view = homeView(home, false, PRESENT, EVERY, EN);
    expect(view.head?.title).toBe("No administrator can sign in");
    expect(view.notices.map((one) => [one.severe, one.title])).toEqual([[true, "Another program uses the port 443"], [false, "Register a second passkey"]]);
    expect(view.notices.map((one) => one.action?.label)).toEqual(["Address and devices", "Register the second passkey"]);
  });

  test("adm_2_7 a notice of attention closes, tells its count, and may be of a later version", () => {
    const home = installation();
    home.notices = [notice({ text: "notice.no-device", place: "devices", count: 4, refusable: false }), notice({ text: "notice.of-tomorrow", place: "elsewhere" })];
    const [first, second] = homeView(home, false, PRESENT, EVERY, EN).notices;
    expect([first?.why, first?.close?.label]).toEqual([["It happened 4 times."], "Close the notice"]);
    expect([second?.title, second?.action?.label]).toEqual(["Needs attention", "State of the services"]);
  });

  test("arc_3_3 the first screen shows the task that runs, with the way to it", () => {
    const home = installation();
    home.task = task() as Mutable<Task>;
    const { running } = homeView(home, false, PRESENT, EVERY, EN);
    expect([running?.title, running?.progress.step, running?.to]).toEqual(["Making a backup", "Step 3 of 5", `/tasks/${task().task}`]);
  });

  test("adm_2_3 a service that needs attention is told, with the word and not only the color", () => {
    const home = installation();
    for (const service of home.services.slice(0, 2)) service.state = "attention";
    const view = homeView(home, false, PRESENT, EVERY, EN);
    expect([view.state, view.title, view.figures[3]?.value]).toEqual(["attention", "2 services need attention", "2 of 4"]);
  });

  test("adm_2_1 case_23 without a recent check or without the connection the page says that it does not know", () => {
    const old = { ...PRESENT, elapsed: 120 };
    const nothing = { ...installation(), services: [] };
    for (const view of [homeView(installation(), true, PRESENT, EVERY, EN), homeView(installation(), false, old, EVERY, EN), homeView(nothing, false, PRESENT, EVERY, EN)]) {
      expect([view.state, view.title, view.figures[3]?.value]).toEqual(["unknown", "We cannot see the state of Ornis now", "—"]);
      expect(view.entries.find((entry) => entry.key === "services")?.hint).toBe("");
      expect(JSON.stringify(view)).not.toContain("Everything works");
    }
    expect(homeView(installation(), true, PRESENT, EVERY, EN).lead).toBe("The last we knew was 12 seconds ago. We keep trying by ourselves.");
    expect(homeView(installation(), false, { ...PRESENT, elapsed: 100 }, EVERY, EN).state).toBe("ok");
  });

  test("adm_2_1 case_23 a severe notice stays in sight below when the state is not known", () => {
    const home = installation();
    home.notices = [notice({ text: "notice.clock-moved", severity: "severe", place: "clock" })];
    const view = homeView(home, true, PRESENT, EVERY, EN);
    expect([view.head, view.state, view.notices.map((one) => one.severe)]).toEqual([null, "unknown", [true]]);
  });

  test("adm_2_1 a failed backup or a certificate that needs attention is never everything works", () => {
    const failed = installation();
    failed.backups.failure = { nights: 1, cause: "other" };
    const certificate = { ...installation(), certificate: "attention" as const };
    const say = (home: typeof failed): unknown => {
      const view = homeView(home, false, PRESENT, EVERY, EN);
      return [view.state, view.title, view.solve?.target];
    };
    expect(say(failed)).toEqual(["attention", "Something needs your attention", { to: PATHS.backups }]);
    expect(say(certificate)).toEqual(["attention", "Something needs your attention", { to: PATHS.address }]);
  });

  test("adm_2_1 the first backup is of tonight only when it is", () => {
    const home = installation();
    home.backups.last = null;
    expect(homeView(home, false, PRESENT, EVERY, EN).backups.hint).toBe(EN.say("home.first-tonight"));
    home.backups.next = "2026-12-26T02:30:00-04:00";
    expect(homeView(home, false, PRESENT, EVERY, EN).backups.hint).toBe(EN.say("home.no-backup"));
  });

  test("exp_2_2 the shape of the page while it loads holds no word of it", () => {
    for (const texts of [EN, ES]) {
      const said: string[] = [];
      JSON.stringify(waitingView(EVERY, texts), (key, value: unknown) => {
        if (typeof value === "string" && !["key", "to", "state", "tone", "weight", "do"].includes(key)) said.push(value);
        return value;
      });
      expect(said.length).toBeGreaterThan(20);
      // As wide as the words of the page, and none of them: the browser tests see that nothing is drawn either.
      const words = new Set(JSON.stringify(homeView(installation(), false, PRESENT, EVERY, texts)).match(/\p{L}{4,}/gu));
      expect((said.join(" ").match(/\p{L}{4,}/gu) ?? []).filter((word) => words.has(word))).toEqual([]);
    }
  });
});

describe("what exists", () => {
  /** Every address that a view leads to. */
  function ways(value: unknown): readonly string[] {
    if (Array.isArray(value)) return value.flatMap(ways);
    if (typeof value !== "object" || value === null) return [];
    return Object.entries(value).flatMap(([key, member]) => (key === "to" && typeof member === "string" ? [member] : ways(member)));
  }

  function everyView(pages: Pages): readonly unknown[] {
    const home = installation();
    home.backups.failure = { nights: 3, cause: "folder_absent" };
    home.notices = ["account", "people", "seals", "backups", "devices", "clock"].map((place, index) => notice({ notice: String(index).repeat(32), place }));
    const services = example<Mutable<Services>>("getServices");
    const [ceyx] = services.services;
    if (ceyx !== undefined) ceyx.state = "down";
    const address = { ...example<Address>("getAddress"), arrived: false };
    return [
      homeView(home, false, PRESENT, pages, EN), servicesView(services, PRESENT, pages, EN), addressView(address, pages, EN),
      backupsView(example<Backups>("getBackups"), PRESENT, pages, EN), firstDeviceView(address, NO_DEVICE_AFTER, pages, EN),
    ];
  }

  test("adm_2_5 no button, row or link leads to a page that this version does not have", () => {
    const found = ways(everyView(PRODUCT));
    expect(found.length).toBeGreaterThan(5);
    for (const path of found) expect(pageOf(path).name, path).not.toBe("absent");
    expect(new Set(ways(everyView(EVERY)))).toContain(PATHS.restore);
  });

  test("adm_2_2 a task that the version does not have is not shown, not even named", () => {
    expect(homeView(installation(), false, PRESENT, EARLIER, EN).entries.at(-1)?.hint).toBe("Report, uninstall");
    expect(homeView(installation(), false, PRESENT, EVERY, ES).entries.at(-1)?.hint).toBe("Informe, claves, pausa, desinstalar");
    expect(homeView(installation(), false, PRESENT, EARLIER, EN).people).toBeNull();
  });

  test("adm_2_5 the pages that the list has are drawn, and an unknown address is absent", () => {
    for (const path of AVAILABLE) expect(pageOf(path).name, path).not.toBe("absent");
    expect([...AVAILABLE].sort()).toEqual(Object.values(PATHS).sort());
    for (const path of ["/person", "/people/a/b", "/people/../keys", "/address/assistant", "/tasks/x", "/tasks/../address", "//example.com", "/ADDRESS"]) expect(pageOf(path).name).toBe("absent");
    expect(pageOf("/backups/")).toEqual({ name: "backups" });
    expect([pageOf("/people/a-1"), pageOf("/people/a-1/invitation")]).toEqual([{ name: "person", person: "a-1" }, { name: "invitation", person: "a-1" }]);
    expect(pageOf(`/tasks/${"a".repeat(32)}`)).toEqual({ name: "task", task: "a".repeat(32) });
  });
});

describe("the services", () => {
  const down = (service: number): Services => {
    const services = example<Mutable<Services>>("getServices");
    const chosen = services.services[service];
    if (chosen !== undefined) Object.assign(chosen, { state: "down", since: "2026-12-23T10:12:00-04:00", cause: { kind: "silent", parameters: {} } });
    return services;
  };
  const labels = (actions: readonly Action[] | undefined): readonly string[] | undefined => actions?.map((action) => action.label);

  test("adm_2_3 each piece has its state in words", () => {
    const view = servicesView(example<Services>("getServices"), PRESENT, EVERY, ES);
    expect(view.services.map(({ title, name, state }) => [title, name, state])).toContainEqual(["Inicio de sesión", "Incluido en Ornis", "Funciona"]);
    expect(view.checked).toBe("Comprobado hace 12 segundos. Se repite cada 30 segundos.");
  });

  test("exp_4_1 the title says what is lost, and the English words of a module go last", () => {
    const services = down(2) as Mutable<Services>;
    const [ceyx, , provider] = services.services;
    if (ceyx === undefined || provider === undefined) throw new Error("no services");
    provider.cause = { kind: "ended", parameters: { code: "3", meaning: "bad file" } };
    const [ended] = servicesView(services, PRESENT, EVERY, EN).down;
    expect(ended?.happened).toBe("The sign-in has not answered since 10:12 (America/La_Paz)");
    expect([ended?.why, ended?.detail]).toEqual(["The other services work.", 'Detail for support: It ended with the code 3: "bad file".']);
    provider.cause = { kind: "clock", parameters: {} };
    const [clock] = servicesView(services, PRESENT, EVERY, EN).down;
    expect(words(clock?.steps[0] ?? [])).toContain("Set the right date and time");
    ceyx.state = "attention";
    expect(servicesView(services, PRESENT, EVERY, EN).down[0]?.why).toBe("");
    provider.service = "later";
    provider.name = "Later";
    expect(servicesView(services, PRESENT, EVERY, EN).down[0]?.happened).toBe("Later has not answered since 10:12 (America/La_Paz)");
  });

  test("adm_2_8 both can be started again, and only Ceyx offers the restore", () => {
    const [ceyx] = servicesView(down(0), PRESENT, EVERY, EN).down;
    const [accipiter] = servicesView(down(1), PRESENT, EVERY, EN).down;
    expect(ceyx?.happened).toBe("The dashboards have not answered since 10:12 (America/La_Paz)");
    expect(accipiter?.happened).toBe("The data queries have not answered since 10:12 (America/La_Paz)");
    expect(ceyx?.why).toBe("The other services work. It is running, but does not answer.");
    expect(labels(ceyx?.actions)).toEqual(["Start it again", "Restore a backup", "Create diagnostic report"]);
    expect(labels(accipiter?.actions)).toEqual(["Start it again", "Create diagnostic report"]);
  });
});

describe("the file of a restore", () => {
  test("bkp_5_1 the latest backup is already chosen, and what a restore kept goes apart, after them", () => {
    const { files } = example<RestoreFiles>("getRestoreFiles");
    const [newest] = files;
    if (newest === undefined) throw new Error("the example has no file");
    const archive = { ...newest, file: "ornis-archive-20261223T120000Z.age", kind: "archive" as const };
    expect(offered([archive, ...files])).toEqual([files, [archive]]);
    expect(latest([archive, ...files])).toBe(newest);
    expect(latest([archive])).toBe(archive);
    expect(latest([])).toBeNull();
  });
});

describe("opening to other devices", () => {
  test("net_1_6 exp_2_3 the question says that Ornis stops, and for how long", () => {
    for (const network of ["Oficina", null]) {
      expect(questionOf({ do: "ask-devices", network }, EN)?.effects).toContain("Ornis stops for about a minute.");
    }
  });
});

describe("the backups", () => {
  test("exp_2_3 a backup that pauses the platform is asked first, with its length", () => {
    const backups = example<Mutable<Backups>>("getBackups");
    expect(backupsView(backups, PRESENT, EVERY, EN).now.target).toEqual({ command: { do: "back-up" } });
    backups.summary.pause = { minutes: 4 };
    const { target } = backupsView(backups, PRESENT, EVERY, EN).now;
    const question = "command" in target ? questionOf(target.command, EN) : null;
    expect(question?.effects).toEqual(["Ornis will stop for about 4 minutes while the backup is made. The dashboards come back by themselves."]);
    expect(questionOf({ do: "ask-back-up", minutes: null }, EN)?.effects[0]).not.toMatch(/\d/);
  });

  test("adm_2_2 the last, the next, the weekly test, and those that are kept", () => {
    const view = backupsView(example<Backups>("getBackups"), PRESENT, EVERY, ES);
    expect(view.figures.map((figure) => figure.value)).toEqual(["Hace 8 horas", "Mañana, 02:30", "Correcta"]);
    expect(view.kept[0]).toMatchObject({ when: whole("2026-12-23 02:30"), detail: "Comprobada · 5,9 GB" });
    expect(view.settings.map((setting) => setting.hint)).toEqual(["«Copias» (E:), 806 GB libres. 7 diarias y 4 semanales.", "Activada, dos servicios públicos"]);
  });

  test("adm_2_1 without a backup, the page says when the first one comes", () => {
    const backups = example<Mutable<Backups>>("getBackups");
    Object.assign(backups, { kept: [], test: { state: "never", at: null } });
    backups.summary.last = null;
    expect(backupsView(backups, PRESENT, EVERY, EN).empty).toContain(whole("tonight: 2026-12-24 02:30 (America/La_Paz)"));
    backups.summary.next = null;
    expect(backupsView(backups, PRESENT, EVERY, EN).empty).not.toContain("tonight");
  });
});

describe("the address", () => {
  const address = (over: Partial<Address> = {}): Address => ({ ...example<Address>("getAddress"), ...over });

  test("adm_2_2 the certificate, its end, and the fingerprint in groups", () => {
    const view = addressView(address(), EVERY, ES);
    expect(view.facts.map((fact) => fact.value)).toEqual(["Al día", whole("2027-01-13 09:15 (America/La_Paz)"), whole("2027-01-03"), whole("Válido hasta 2046-12-14"), "Cerrado. Solo su red interna."]);
    expect(view.fingerprint).toHaveLength(8);
    expect(fingerprintGroups(address().root?.fingerprint ?? "").join("")).toBe(address().root?.fingerprint);
  });

  test("adm_2_2 with a public certificate there is nothing to install on a device", () => {
    const view = addressView(address({ root: null }), EVERY, EN);
    expect([view.devices, view.fingerprint]).toEqual([null, null]);
  });

  test("exp_3_1 the way opens only to the internal network, and says so before", () => {
    const view = openView(address({ devices: "only_this_computer", root: null }), EN);
    expect(view.hint).toContain("The internet stays closed.");
    expect(view.steps.map((step) => step.state)).toEqual(["Pending", "Pending", "Pending", "Pending"]);
    expect(questionOf({ do: "ask-devices", network: null }, EN)?.note).toBe(EN.say("console.confirmation.sign-again"));
  });

  test("net_1_6 exp_7_5 a step says what it will do until it ends, and what it did only then", () => {
    const said = (state: "waiting" | "running" | "done" | "attention" | "failed", parameters = {}): readonly string[] =>
      stepViews("devices", ["network", "firewall", "names", "sleep"].map((step) => ({ step, state, parameters: { network: "Oficina", ...parameters } })), EN).map((step) => step.detail);
    const before = [
      "We will check that your network is a private one.",
      "We will let in only your internal network.",
      "The other devices will be able to find this address.",
      "We will check whether this computer sleeps by itself: while it sleeps, nobody can use Ornis.",
    ];
    expect(said("waiting")).toEqual(before);
    expect(said("running")).toEqual(before);
    // The computer that does not sleep, and the one that does.
    expect(said("done")).toEqual(["“Oficina” is a private network.", "Only your internal network gets in.", "The other devices now find this address.", "This computer does not sleep while plugged in."]);
    expect(said("attention", { minutes: "30" })[3]).toBe("This computer sleeps after 30 minutes without use. We recommend that it does not while plugged in.");
    expect(said("failed")).toEqual(["", "", "", ""]);
    expect(openView(address({ devices: "only_this_computer", root: null }), EN).steps.map((step) => step.detail)).toEqual(before);
  });

  test("exp_1_3 a public network changes nothing, and says each step", () => {
    const failed = task({ kind: "devices", state: "failed", problem: { status: 409, code: "ORN_INS_NETWORK_PUBLIC", text: null, parameters: { network: "Oficina" }, identifier: "a".repeat(32) } });
    const problem = openProblem(failed, address(), EN);
    expect(problem?.view.happened).toBe("Windows treats the network “Oficina” as public");
    expect(problem?.view.steps.map(words)).toHaveLength(3);
    expect(problem?.view.actions.map((action) => action.label)).toEqual(["Check again"]);
    expect(problem?.settings).toMatch(/^ms-settings:/);
    expect(openProblem(task({ kind: "devices", state: "failed" }), address(), EN)?.settings).toBeNull();
  });

  test("adm_2_2 a device that does not arrive in 2 minutes has its causes, in order", () => {
    const waiting = address({ arrived: false });
    expect(firstDeviceView(waiting, NO_DEVICE_AFTER - 1, EVERY, EN).causes).toEqual([]);
    expect(firstDeviceView(waiting, NO_DEVICE_AFTER, EVERY, EN).causes.map((cause) => cause.title)).toEqual([
      "It is on another Wi-Fi network", "It uses a VPN", "The network keeps devices apart", "It does not find the name",
    ]);
    // Nor with a domain or the certificate of a company, where nothing is installed on a device (NET-2.6).
    expect(firstDeviceView(address({ arrived: false, root: null }), NO_DEVICE_AFTER, EVERY, EN).causes).toHaveLength(3);
    // No button leads to the assistant where it has no page (ADM-2.5).
    expect(firstDeviceView(waiting, NO_DEVICE_AFTER, new Pages([PATHS.guide]), EN).causes).toHaveLength(3);
    expect(firstDeviceView(address(), NO_DEVICE_AFTER, EVERY, EN).causes).toEqual([]);
  });

  test("adm_2_2 the code is drawn from its rows, with the margin that a camera needs", () => {
    expect(qrPath(["101", "010", "111"])).toEqual({ box: "-4 -4 11 11", path: "M0 0h1v1h-1zM2 0h1v1h-1zM1 1h1v1h-1zM0 2h3v1h-3z" });
  });
});

describe("the assistant of names", () => {
  const names = (over: Partial<Names> = {}): Names => ({ ...example<Names>("getNames"), ...over });

  test("net_2_6 each system has its own line, and nothing is shown without an address", () => {
    const { lines } = names();
    const line = (system: "windows" | "macos" | "linux"): string | undefined => computerSteps(names(), system, EN)[0]?.line;
    expect([line("windows"), line("macos"), line("linux")]).toEqual([lines?.windows, lines?.unix, lines?.unix]);
    const away = names({ address: null, lines: null });
    expect([computerSteps(away, "linux", EN), routerSteps(away, EN)]).toEqual([[], []]);
  });

  test("net_2_6 a network without a name is said without one", () => {
    const first = (network: string | null): string => firstSteps(names({ network }), ES).map(({ how }) => words(how)).join(" ");
    expect(first("Oficina")).toContain("Conéctelo a la red Oficina, sin datos móviles.");
    expect(first(null)).toContain("Conéctelo a la misma red que esta computadora, sin datos móviles.");
  });

  test("net_2_6 case 2n only a device that arrives while the page is open counts", () => {
    const opened = names().clock.now;
    expect(hasArrived(names(), opened)).toBe(false);
    expect(hasArrived(names({ last_arrival: opened }), opened)).toBe(true);
    expect(hasArrived(names({ last_arrival: "2026-12-23T10:43:11-04:00" }), opened)).toBe(false);
    expect(hasArrived(names({ last_arrival: "2026-12-23T10:43:12-05:00" }), "2026-12-23T10:43:12-04:00")).toBe(true);
    expect(hasArrived(names({ last_arrival: "2026-12-23T10:44:00-04:00" }), opened)).toBe(true);
  });

  test("net_2_6 back returns to where the person came from", () => {
    const back = (page: Parameters<typeof wayBack>[0]): string => wayBack(page, EN).to;
    const task = "a".repeat(32);
    expect([back({ name: "address" }), back({ name: "devices" }), back({ name: "task", task }), back({ name: "home" }), back({ name: "absent" })]).toEqual([
      "/address", "/address/devices", `/tasks/${task}`, "/", "/address",
    ]);
  });
});

describe("the task", () => {
  test("arc_3_3 a task whose beginning nobody knows says who began it, and no moment", () => {
    const lead = (started_by: Task["started_by"]): string => taskView(task({ started: null, started_by }), PRESENT, EN).lead;
    expect(lead({ name: "Eva", you: true })).toBe("You started it.");
    expect(lead({ name: "Lucía", you: false })).toBe("Lucía started it.");
    expect(lead(null)).toBe("Ornis started it.");
  });

  test("arc_3_3 its step, its text and the time left", () => {
    const view = taskView(task(), PRESENT, EN);
    expect([view.title, view.lead]).toEqual(["Making a backup", "You started it at 10:42 (America/La_Paz)."]);
    expect([view.progress.step, view.progress.left, view.progress.part]).toEqual(["Step 3 of 5", "About 2 minutes left", 0.4]);
    expect(view.steps.map((step) => step.state)).toEqual(["Correct", "Correct", "Running", "Pending", "Pending"]);
    expect(taskView(task({ seconds_left: 5 }), PRESENT, EN).progress.left).toBe("Almost ready");
    expect(taskView(task({ seconds_left: null }), PRESENT, EN).progress.left).toBe("");
  });

  test("exp_2_3 a task that pauses the platform does not say that the dashboards work", () => {
    expect(taskView(task(), PRESENT, EN).promise).toContain("The dashboards work meanwhile.");
    expect(taskView(task({ pauses: true }), PRESENT, EN).promise).not.toContain("dashboards");
  });

  test("arc_3_3 finished, undone, failed and unsettled each say what became of it", () => {
    const ended = { ended: "2026-12-23T10:44:00-04:00", seconds_left: null } as const;
    const good = taskView(task({ ...ended, state: "finished", backup: { bytes: 5_900_000_000, folder: { label: "Copias", place: "E:" } } }), PRESENT, EN);
    expect([good.title, good.lead]).toEqual(["Backup finished", whole("2026-12-23 10:44 (America/La_Paz), 5.9 GB, on “Copias” (E:)")]);
    expect(taskView(task({ ...ended, state: "finished", interrupted: true }), PRESENT, EN).interruption).toBe("The task backup was interrupted and is now finished.");
    expect(taskView(task({ ...ended, state: "undone", interrupted: true }), PRESENT, EN).interruption).toContain("Nothing changed.");
    expect(taskView(task({ ...ended, state: "unsettled" }), PRESENT, EN).problem?.happened).toBe("The task backup could not be undone completely");
    expect(taskView(task({ ...ended, state: "failed" }), PRESENT, EN).problem?.happened).toBe("Ornis could not complete this action");
  });

  test("arc_3_3 a task and a step of a later version are shown without a hole", () => {
    const later = task({ kind: "tomorrow", steps: [{ step: "one", state: "running", parameters: {} }] });
    const view = taskView(later, PRESENT, EN);
    expect([view.title, view.steps, view.progress.step]).toEqual(["Task running: task of Ornis", [], "Step 1 of 1"]);
    expect(taskView(task({ steps: [] }), PRESENT, EN).progress.part).toBe(0);
  });

  test("arc_3_3 with the connection lost, the last thing known stays in sight", () => {
    const view = lostView(task(), PRESENT, "Oficina", EN);
    expect(view.step).toBe("Step 3 of 5: copy the dashboards");
    expect(view.lastKnown).toBe("The last we knew: 10:43 (America/La_Paz)");
    expect(words(view.check)).toContain("the network Oficina");
    expect(words(lostView(task(), PRESENT, null, EN).check)).toContain("on your network");
  });
});

describe("the last step of uninstalling", () => {
  const over = { kind: "uninstall", steps: [], backup: null, question: null } as const;
  const folder = { label: "Copias", place: "E:" };

  test("adm_8_1 once the last backup is ready, the page says the step that is left and where", () => {
    const ended = task({ ...over, state: "finished", last_step: { folder, system: "windows" } });
    const view = taskView(ended, PRESENT, EN);
    expect(view.title).toBe(EN.say("uninstall.last-step.title"));
    expect(view.lead).toContain("Copias");
    expect(view.origin.to).toBe("/other-tasks");
    expect(lastStep("windows", EN)).toContain("Installed apps");
    expect(lastStep("linux", EN)).toBe("On that computer, open a terminal and type:");
  });

  test("adm_8_1 a last backup that failed says so, and no step", () => {
    const view = taskView(task({ ...over, state: "failed", problem: null }), PRESENT, EN);
    expect(view.title).not.toBe(EN.say("uninstall.last-step.title"));
    expect(view.problem).not.toBeNull();
  });
});

describe("errors, the record and the versions", () => {
  const busy = { status: 409, code: "ORN_ADM_BUSY", text: "error.busy", parameters: {}, identifier: "a".repeat(32), task: { task: "b".repeat(32), kind: "backup", expected_end: "2026-12-23T10:44:00-04:00", zone: "America/La_Paz" } };

  test("exp_4_1 the text, what to do and the code beside it", () => {
    const view = problemView(busy, { do: "back-up" }, EN);
    expect(view.happened).toBe("Another task is running: backup. Expected end: 10:44 (America/La_Paz)");
    expect(view.actions.map((action) => action.label)).toEqual(["See the task", "Try again"]);
    expect(view.code).toBe("ORN_ADM_BUSY");
  });

  test("exp_4_1 an error without a text still says what to do, with its code and identifier", () => {
    const view = problemView({ ...busy, code: "ORN_ADM_ORDER_REFUSED", text: "error.unheard-of" }, null, EN);
    expect([view.happened, view.code, view.identifier]).toEqual(["Ornis could not complete this action", "ORN_ADM_ORDER_REFUSED", busy.identifier]);
    expect(problemView(null, null, EN).steps).toHaveLength(1);
  });

  test("prc_5_2 a failure has its own step, and one that the browser does not know has that of its text", () => {
    const refused = { status: 409, code: "ORN_PRC_FOLDER_REFUSED", text: "error.folder-refused", parameters: { folder: "E:\\" }, identifier: "0".repeat(32) };
    const step = (next?: string) => problemView({ ...refused, ...(next === undefined ? {} : { next }) }, null, EN).steps[0]?.map((run) => run.text).join("");
    expect(step("error.folder-refused.next.fat32")).toBe(EN.say("error.folder-refused.next.fat32"));
    for (const unknown of [undefined, "error.folder-refused.next.unheard-of", "app.retry"]) expect(step(unknown)).toBe(EN.say("error.folder-refused.next"));
  });

  test("adm_2_2 the record by days, with the words of each action, and the key of an unknown one", () => {
    const page = example<Mutable<RecordPage>>("getRecord");
    page.entries.push({ entry: 1, at: "2026-12-21T01:00:00-04:00", action: "later.action", actor: "rescue", name: null, target: { odd: "1" } });
    const view = recordView(page, page.entries, EN);
    expect(view.days.map((day) => day.day)).toEqual([whole("2026-12-23"), whole("2026-12-22"), whole("2026-12-21")]);
    expect(view.days.flatMap((day) => day.entries.map((entry) => entry.what))).toEqual([
      "Backup made", "Lucía Fernández went from Reader to Author", "Joaquín Vega accepted the invitation", "Tomás Quispe is an administrator", "Second passkey: “I do not want it”", "later.action",
    ]);
    expect(view.days[2]?.entries.at(-1)?.who).toBe("Rescue");
  });

  const entry = (number: number): RecordPage["entries"][number] => ({ entry: number, at: "2026-12-21T01:00:00-04:00", action: "backup", actor: "ornis", name: null, target: {} });
  const pageOfEntries = (numbers: readonly number[], more: boolean): RecordPage => ({ ...example<RecordPage>("getRecord"), entries: numbers.map(entry), more });
  const shownBy = (log: RecordLog): unknown => [log.state.get().entries.map((one) => one.entry), log.state.get().more];

  test("adm_6_6 new entries that push others out of the page leave no gap", async () => {
    const all = Array.from({ length: 12 }, (_, index) => 12 - index);
    const asked: number[] = [];
    const log = new RecordLog((before) => {
      asked.push(before);
      const older = all.filter((one) => one < before);
      return Promise.resolve(pageOfEntries(older.slice(0, 3), older.length > 3));
    });
    log.learn(pageOfEntries([5, 4, 3], true));
    await log.loadMore();
    expect(shownBy(log)).toEqual([[5, 4, 3, 2, 1], false]);
    log.learn(pageOfEntries([12, 11, 10], true));
    expect(shownBy(log)).toEqual([[12, 11, 10], true]);
    await settle();
    expect(shownBy(log)).toEqual([all, false]);
    expect(asked).toEqual([3, 10, 7]);
  });

  test("adm_6_6 a number that ornis does not have is no gap, and an answer in disorder ends", async () => {
    const log = new RecordLog(() => Promise.resolve(pageOfEntries([9, 2, 6, 1], false)));
    log.learn(pageOfEntries([9, 7, 7, 8], true));
    expect(shownBy(log)).toEqual([[9, 7], true]);
    await log.loadMore();
    expect(shownBy(log)).toEqual([[9, 7, 2, 1], false]);
  });

  test("adm_6_6 older entries that could not be read are told, and can be asked again", async () => {
    let page: RecordPage | null = null;
    const log = new RecordLog(() => Promise.resolve(page));
    log.learn(pageOfEntries([5, 4], true));
    await log.loadMore();
    expect(log.state.get()).toMatchObject({ failed: true, busy: false, more: true });
    page = pageOfEntries([3], false);
    await log.loadMore();
    expect(log.state.get()).toMatchObject({ failed: false, more: false });
  });

  test("eng_1_15 a day that comes back has a key of its own", () => {
    const page = pageOfEntries([3, 2, 1], false);
    const entries = page.entries.map((one, index) => (index === 1 ? { ...one, at: "2026-12-20T01:00:00-04:00" } : one));
    const { days } = recordView(page, entries, EN);
    expect([days.map((day) => day.day), new Set(days.map((day) => day.key)).size]).toEqual([[whole("2026-12-21"), whole("2026-12-20"), whole("2026-12-21")], 3]);
  });

  test("acs_3_7 a setting has the name that a person knows, and one without words stays as it is", () => {
    const page = pageOfEntries([4, 3, 2, 1], false);
    const items = [["setting.changed", "backup.folder"], ["setting.changed", "backup.weekly_kept"], ["choice.not_wanted", "outside-copy"], ["setting.changed", "other.key"]] as const;
    const entries = page.entries.map((one, index) => ({ ...one, action: items[index]?.[0] ?? "", target: { item: items[index]?.[1] ?? "" } }));
    const said = recordView(page, entries, EN).days.flatMap((day) => day.entries.map((entry) => entry.what));
    expect(said).toEqual(["Setting changed: folder of the backups", "Setting changed: number of backups that are kept", "Marked as not wanted: outside copy of the seals", "Setting changed: other.key"]);
  });

  test("adm_2_2 an altered record says the first entry that fails, and nothing is repaired", () => {
    const page = { ...example<RecordPage>("getRecord"), altered: 57 };
    expect(recordView(page, page.entries, EN).altered?.why).toBe("The first entry that fails is 57.");
    expect(questionOf({ do: "ask-review", head: page.head }, EN)?.effects[0]).toContain("Nothing is repaired.");
    expect(questionOf({ do: "ask-review", head: page.head }, EN)?.go.target).toEqual({ command: { do: "review-record", head: page.head } });
  });

  test("exp_3_2 uninstalling states its effect, and Cancel is first", () => {
    const question = questionOf({ do: "ask-uninstall" }, EN);
    expect(question?.effects).toHaveLength(2);
    expect([question?.careful, question?.go.weight]).toEqual([true, "danger"]);
  });

  test("exp_6_2 the page of the versions checks nothing by itself: it leads to the download page", () => {
    const view = versionsView(example<Versions>("getVersions"), ES);
    expect(view.parts[0]).toMatchObject({ name: "Tableros (Ceyx)", value: "0.4.0" });
    expect(view.download).toMatch(/^https:/);
  });

  test("exp_5_1 the theme follows the device, and paper is light", () => {
    const of = (dark: boolean, moreContrast: boolean, printing = false): string => themeOf({ dark, moreContrast, printing });
    expect([of(false, false), of(true, false), of(false, true), of(true, true)]).toEqual(["light", "dark", "high-contrast-light", "high-contrast-dark"]);
    expect([of(true, false, true), of(true, true, true)]).toEqual(["light", "high-contrast-light"]);
  });
});
