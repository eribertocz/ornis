/** What the pages of the address and of the other devices say (NET-1.6, NET-2.4, INS-5.5). */

import type { Address, Problem, Task } from "../../generated/interface";
import { command, lead, type Action } from "./command";
import { PATHS, type Pages } from "./pages";
import { problemView, type ProblemView } from "./problem";
import { stepViews, type StepView } from "./task";
import type { Run, Texts } from "./texts";
import { dayOf, fullMoment } from "./time";

/** The steps of NET-1.6, before they begin. */
const STEPS = ["network", "firewall", "names", "sleep"] as const;
const PUBLIC_NETWORK = "ORN_INS_NETWORK_PUBLIC";
/** The page of Windows where a person changes the kind of network; `ornis` never does (INS-5.2). */
const NETWORK_SETTINGS = "ms-settings:network-status";

/** The seconds without a device after which the causes are shown (INS-5.5). */
export const NO_DEVICE_AFTER = 120;

/** A fact of the certificate. */
export interface Fact {
  readonly name: string;
  readonly value: string;
  readonly tone: "plain" | "positive" | "warning";
}

/** The code that a camera reads, with its address in letters. */
export interface GuideCode {
  readonly rows: readonly string[];
  readonly address: string;
  readonly label: string;
}

/** The page of the address. */
export interface AddressView {
  readonly address: string;
  readonly devices: { readonly title: string; readonly hint: string; readonly action: Action; readonly adds: boolean; readonly help: string | null } | null;
  readonly facts: readonly Fact[];
  /** The fingerprint in groups of four pairs, which is how a person compares it. */
  readonly fingerprint: readonly string[] | null;
}

/** A fingerprint in groups of four pairs. */
export function fingerprintGroups(fingerprint: string): readonly string[] {
  return fingerprint.match(/(?:[0-9A-F]{2}:?){1,4}/g) ?? [];
}

function facts(address: Address, texts: Texts): readonly Fact[] {
  const { certificate, root, clock } = address;
  const current = certificate.state === "current";
  const internal = address.devices === "others" ? "address.internet-internal" : "address.internet-closed";
  const plain = (name: string, value: string): Fact => ({ name, value, tone: "plain" });
  return [
    { name: texts.say("address.state"), value: texts.say(current ? "address.current" : "state.attention"), tone: current ? "positive" : "warning" },
    plain(texts.say("address.until"), fullMoment(certificate.until, clock.zone, texts)),
    plain(texts.say("address.renews"), dayOf(certificate.renews)),
    ...(root === null ? [] : [plain(texts.say("address.root"), texts.say("address.root-until", { day: dayOf(root.until) }))]),
    plain(texts.say("address.internet"), texts.say(address.internet === "open" ? "console.internet.open" : internal)),
  ];
}

/** With a public or company certificate, a device installs nothing: there is nothing to add. */
function devicesPart(address: Address, pages: Pages, texts: Texts): AddressView["devices"] {
  if (address.devices === "only_this_computer") {
    const action = lead(texts.say("address.allow"), PATHS.devices, "primary");
    return { title: texts.say("address.only"), hint: texts.say("address.only-hint"), action, adds: false, help: null };
  }
  if (address.root === null || !pages.has(PATHS.guide)) return null;
  const action = lead(texts.say("address.add"), PATHS.guide, "primary");
  const help = pages.has(PATHS.names) ? texts.say("names.title") : null;
  return { title: texts.say("address.devices"), hint: texts.say("address.devices-hint"), action, adds: true, help };
}

/** What the page of the address says. */
export function addressView(address: Address, pages: Pages, texts: Texts): AddressView {
  return {
    address: address.address,
    devices: devicesPart(address, pages, texts),
    facts: facts(address, texts),
    fingerprint: address.root === null ? null : fingerprintGroups(address.root.fingerprint),
  };
}

/** The question before the way is opened: its effect in one sentence (EXP-3.2). */
export interface OpenView {
  readonly steps: readonly StepView[];
  readonly hint: string;
  readonly action: Action;
}

/** What will change, before anything does. */
export function openView(address: Address, texts: Texts): OpenView {
  const { network } = address;
  return {
    steps: stepViews("devices", STEPS.map((step) => ({ step, state: "waiting" as const, parameters: {} })), texts),
    hint: network === null ? texts.say("console.devices.hint-unnamed") : texts.say("devices.change-hint", { network }),
    action: command(texts.say("address.allow"), { do: "ask-devices", network }, "primary"),
  };
}

/** A cause of a device that does not arrive, with its step. */
export interface CauseView {
  readonly title: string;
  readonly step: readonly Run[];
  /** The page that solves it. */
  readonly action: Action | null;
}

/** The proof with a real device. */
export interface FirstDeviceView {
  readonly code: GuideCode | null;
  readonly arrived: boolean;
  /** The causes of INS-5.5, in its order, once 2 minutes passed. */
  readonly causes: readonly CauseView[];
  /** What follows, once the page of the guide exists (ADM-2.5). */
  readonly install: Action | null;
}

/** The causes of a device that does not arrive, in the order of INS-5.5. The assistant of names exists only with the local authority. */
function causes({ network, root }: Address, pages: Pages, texts: Texts): readonly CauseView[] {
  const wifi = network === null ? texts.runs("devices.cause-wifi-next-unnamed") : texts.runs("devices.cause-wifi-next", { network });
  return [
    { title: texts.say("devices.cause-wifi"), step: wifi, action: null },
    { title: texts.say("devices.cause-vpn"), step: texts.runs("devices.cause-vpn-next"), action: null },
    { title: texts.say("devices.cause-apart"), step: texts.runs("devices.cause-apart-next"), action: null },
    ...(root !== null && pages.has(PATHS.names) ? [{ title: texts.say("devices.cause-name"), step: texts.runs("devices.cause-name-next"), action: lead(texts.say("devices.assistant"), PATHS.names) }] : []),
  ];
}

/** What the page says once the others may enter; `waited`, the seconds since then. */
export function firstDeviceView(address: Address, waited: number, pages: Pages, texts: Texts): FirstDeviceView {
  const { root, arrived } = address;
  const code = root === null ? null : { rows: root.code, address: root.address, label: texts.say("devices.qr", { address: root.address }) };
  const install = code !== null && pages.has(PATHS.guide) ? lead(texts.say("devices.install"), PATHS.guide, "primary") : null;
  return { code, arrived, install, causes: arrived || waited < NO_DEVICE_AFTER ? [] : causes(address, pages, texts) };
}

/** Why the way could not be opened, and whether the person changes it in a page of Windows. */
export interface OpenProblem {
  readonly view: ProblemView;
  readonly settings: string | null;
}

/** A public network of Windows has its own steps; any other error its text. */
export function openProblem(task: Task, address: Address, texts: Texts): OpenProblem | null {
  if (task.state !== "failed") return null;
  const problem: Problem | null = task.problem;
  const again = { do: "ask-devices", network: address.network } as const;
  const view = problemView(problem, again, texts);
  if (problem?.code !== PUBLIC_NETWORK) return { view, settings: null };
  const network = problem.parameters["network"] ?? address.network ?? "";
  return {
    view: {
      ...view,
      happened: texts.say("devices.public", { network }),
      why: texts.say("devices.public-why"),
      steps: [texts.runs("devices.public-1"), texts.runs("devices.public-2"), texts.runs("devices.public-3")],
      actions: [command(texts.say("devices.check-again"), again, "primary")],
    },
    settings: NETWORK_SETTINGS,
  };
}
