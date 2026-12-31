/** What the page of the services says (ADM-2.3, PRC-2.6). */

import type { ServiceState, Services } from "../../generated/interface";
import { command, lead } from "./command";
import { PATHS, type Pages } from "./pages";
import type { ProblemView } from "./problem";
import { shown } from "./shown";
import type { Texts } from "./texts";
import { ago, fullMoment, hourWithZone, type Present } from "./time";

/** The state of a mark: an icon that always has a word beside it. */
export type Mark = "waiting" | "running" | "ok" | "attention" | "bad";

const KNOWN = ["ceyx", "accipiter", "provider", "ornis"] as const;
const MARKS = { works: "ok", attention: "attention", down: "bad", paused: "waiting" } as const;

/** A piece in the list. */
export interface ServiceView {
  readonly key: string;
  readonly mark: Mark;
  /** The words of the state, those of `texts.md`: a color never speaks alone. */
  readonly state: string;
  readonly title: string;
  readonly name: string;
  readonly why: string;
}

/** The name that a person knows, such as Ceyx. */
export function serviceName(service: Pick<ServiceState, "service" | "name">, texts: Texts): string {
  return service.name === null ? texts.say("services.included") : shown(service.name);
}

/** What it does, such as Dashboards; its name for a piece that this version does not know. */
function serviceTitle(service: ServiceState, texts: Texts): string {
  const known = KNOWN.find((one) => one === service.service);
  return known === undefined ? serviceName(service, texts) : texts.say(`services.${known}`);
}

function serviceView(service: ServiceState, texts: Texts): ServiceView {
  const title = serviceTitle(service, texts);
  const name = serviceName(service, texts);
  return {
    key: service.service,
    mark: MARKS[service.state],
    state: texts.say(`state.${service.state}`),
    title,
    name: name === title ? "" : name,
    why: service.state === "attention" ? texts.say("services.attention") : "",
  };
}

/** A service that does not answer: what happened, what to do, and the ways out. */
export type DownView = ProblemView & { readonly key: string };

/** What the person loses while a piece does not answer. */
const LOST = {
  ceyx: "console.services.boards-down",
  accipiter: "console.services.data-down",
  provider: "console.services.sign-in-down",
} as const;

/** The title says what is lost; for a piece that no text names, that it does not answer. */
function downTitle(service: ServiceState, present: Present, texts: Texts): string {
  if (service.since === null) return texts.say("console.services.one-down");
  const time = hourWithZone(service.since, present, texts);
  const lost = Object.entries(LOST).find(([one]) => one === service.service)?.[1];
  if (lost !== undefined) return texts.say(lost, { time });
  const [happened = ""] = texts.sentences("error.service-down.happened", { service: serviceName(service, texts), time, cause: "" });
  return happened.replace(/\.$/, "");
}

/** Where the cause goes: the words of a module are in English and go last, for support. */
function causeOf(service: ServiceState, texts: Texts): Pick<ProblemView, "steps"> & { readonly why: string; readonly detail: string } {
  const { kind, parameters } = service.cause ?? { kind: "unknown", parameters: {} };
  const cause = texts.say(`error.service-down.cause.${kind}`, parameters);
  const next = [texts.runs("error.service-down.next")];
  if (kind === "ended") return { why: "", steps: next, detail: texts.say("console.services.detail", { cause }) };
  // That of the clock is already the step that solves it.
  if (kind === "clock") return { why: "", steps: [texts.runs("error.service-down.cause.clock")], detail: "" };
  return { why: cause, steps: next, detail: "" };
}

function downView(service: ServiceState, services: Services, present: Present, pages: Pages, texts: Texts): DownView {
  // Only for the dashboards (ADM-2.8, ADM-5.2).
  const moment = service.service === "ceyx" && pages.has(PATHS.restore) ? services.last_backup : null;
  const restore = moment === null ? [] : [texts.runs("services.restore", { moment: fullMoment(moment, present.clock.zone, texts) })];
  const othersWork = services.services.every((one) => one === service || one.state === "works");
  const { why, steps, detail } = causeOf(service, texts);
  return {
    key: service.service,
    tone: "negative",
    icon: "circle-alert",
    happened: downTitle(service, present, texts),
    why: [othersWork ? texts.say("console.services.others-work") : "", why].filter((one) => one !== "").join(" "),
    steps: [...steps, ...restore],
    actions: [
      command(texts.say("console.service.start-again"), { do: "start-service", service: service.service }, "primary"),
      ...(moment === null ? [] : [lead(texts.say("backups.restore-one"), PATHS.restore)]),
      lead(texts.say("other.report"), PATHS.report),
    ],
    code: "ORN_PRC_SERVICE_DOWN",
    identifier: "",
    detail,
  };
}

/** The page. */
export interface ServicesView {
  readonly checked: string;
  readonly down: readonly DownView[];
  readonly services: readonly ServiceView[];
}

/** What the page says. */
export function servicesView(services: Services, present: Present, pages: Pages, texts: Texts): ServicesView {
  return {
    checked: texts.say("services.checked", { ago: ago(services.checked, present, texts) }),
    down: services.services
      .filter((service) => service.state === "down")
      .map((service) => downView(service, services, present, pages, texts)),
    services: services.services.map((service) => serviceView(service, texts)),
  };
}
