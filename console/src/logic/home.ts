/**
 * What the first screen says (ADM-2.1): "Everything works" and the last backup, and what needs
 * attention only when something does.
 */

import type { Installation, ServiceState } from "../../generated/interface";
import { backUpNow, folderName, lastBackup, nextBackup, type Figure } from "./backups";
import { command, lead, type Action } from "./command";
import { noticeView, type NoticeView } from "./notices";
import { PATHS, taskPath, type Pages, type Path } from "./pages";
import { progressOf, taskTitle, type Progress } from "./task";
import type { Texts } from "./texts";
import { age, ago, fullMoment, isTonight, type Present } from "./time";

/** An entry that leads to a page. */
export interface Entry {
  readonly key: "address" | "services" | "record" | "versions" | "other";
  readonly to: Path;
  readonly title: string;
  readonly hint: string;
}

/** The pause that a person began. */
export interface PauseView {
  readonly title: string;
  readonly began: string;
  readonly why: string;
  readonly resume: Action;
}

/** The task that is running, seen from the first screen. */
export interface RunningView {
  readonly title: string;
  readonly progress: Progress;
  readonly to: Path;
}

/** The first screen. */
export interface HomeView {
  readonly state: "ok" | "attention" | "bad" | "unknown" | "rest";
  readonly title: string;
  readonly lead: string;
  /** The severe notice that takes the head of the page. */
  readonly head: NoticeView | null;
  /** What a pause means and "Resume" (PRC-3.2): in the head, or after a severe notice. */
  readonly pause: PauseView | null;
  /** The way to the services, when one of them is the news. */
  readonly solve: Action | null;
  readonly figures: readonly Figure[];
  readonly running: RunningView | null;
  readonly notices: readonly NoticeView[];
  readonly backups: { readonly title: string; readonly hint: string; readonly action: Action };
  /** The card of the people, once its page exists (ADM-2.5). */
  readonly people: { readonly title: string; readonly hint: string; readonly to: Path; readonly action: Action | null } | null;
  readonly entries: readonly Entry[];
}

/** The wait until the next read, in milliseconds: shorter while the progress of a task is in sight. */
export const rhythmOf = (installation: Installation): number => (installation.task === null ? 30_000 : 5_000);

const count = (services: readonly ServiceState[], state: ServiceState["state"]): number =>
  services.filter((service) => service.state === state).length;

/** The seconds after which a check no longer says how things are (ADM-2.1). */
const RECENT = 120;

/** What is said of a pause, which is no fault: a person asked for it. */
export function pauseView({ paused }: Installation, present: Present, texts: Texts): PauseView | null {
  if (paused === null) return null;
  const moment = fullMoment(paused.since, present.clock.zone, texts);
  const { started_by: by } = paused;
  const person = by === null ? moment : texts.say("console.task.started-by-person", { name: by.name, moment });
  return {
    title: texts.say("console.home.paused"),
    began: by?.you === true ? texts.say("console.task.started-by-you", { moment }) : person,
    why: texts.say("pause.safe"),
    resume: {
      ...command(texts.say("pause.resume"), { do: "give", order: "resumeOrnis", after: { say: texts.say("pause.resumed") } }, "primary"),
      waiting: texts.say("pause.resuming"),
    },
  };
}

/** What the head of the page says. */
type Headline = Pick<HomeView, "state" | "title" | "lead" | "solve">;

/** What needs a look although every service works, and where: the backups first, then the certificate. */
function overlooked(installation: Installation, texts: Texts): Action | null {
  if (installation.backups.failure !== null) return lead(texts.say("backups.title"), PATHS.backups, "primary");
  return installation.certificate === "current" ? null : lead(texts.say("address.title"), PATHS.address, "primary");
}

/** The strongest thing on the page: a severe notice, then the services, then that all is well. */
function headline(installation: Installation, head: NoticeView | null, present: Present, texts: Texts): Headline {
  const checked = texts.say("home.checked", { ago: ago(installation.checked, present, texts) });
  const down = count(installation.services, "down");
  const slow = count(installation.services, "attention");
  const solve = lead(texts.say("services.title"), PATHS.services, "primary");
  if (head !== null) {
    const dashboards = installation.services.find((service) => service.service === "ceyx");
    const calm = dashboards?.state === "works";
    return { state: "bad", title: head.title, lead: texts.say(calm ? "home.severe-dashboards-work" : "console.notice.severe"), solve: null };
  }
  const pause = pauseView(installation, present, texts);
  if (pause !== null) return { state: "rest", title: pause.title, lead: pause.began, solve: null };
  if (down > 0) {
    const title = down === 1 ? texts.say("console.services.one-down") : texts.say("console.services.some-down", { count: down });
    return { state: "bad", title, lead: checked, solve };
  }
  if (slow > 0) {
    const title = slow === 1 ? texts.say("console.services.one-attention") : texts.say("console.services.some-attention", { count: slow });
    return { state: "attention", title, lead: checked, solve };
  }
  const look = overlooked(installation, texts);
  if (look !== null) return { state: "attention", title: texts.say("console.home.attention"), lead: checked, solve: look };
  return { state: "ok", title: texts.say("home.works"), lead: checked, solve: null };
}

/** Without a recent check or without the connection, the page says that it does not know. */
function unknown(installation: Installation, present: Present, texts: Texts): Headline {
  const last = ago(installation.checked, present, texts);
  return { state: "unknown", title: texts.say("console.home.unknown"), lead: texts.say("console.home.unknown.why", { ago: last }), solve: null };
}

function figures(installation: Installation, known: boolean, present: Present, texts: Texts): readonly Figure[] {
  const { services, backups, people } = installation;
  const works = count(services, "works");
  const paused = count(services, "paused");
  const detail = paused === 0 ? texts.say("home.services-work") : texts.say("pause.services", { count: paused });
  return [
    lastBackup(backups, present, texts, texts.say("home.last-backup")),
    nextBackup(backups, present, texts, texts.say("home.next-backup")),
    // Only the provider of a company knows its persons.
    ...(people === null ? [] : [{ name: texts.say("home.people"), value: String(people.active), detail: texts.say("home.administrators", { count: people.administrators }), tone: "plain" as const }]),
    known
      ? { name: texts.say("home.services"), value: texts.say("home.services-count", { works, all: services.length }), detail, tone: "plain" }
      : { name: texts.say("home.services"), value: "—", detail: "", tone: "plain" },
  ];
}

function backupsCard(installation: Installation, present: Present, pages: Pages, texts: Texts): HomeView["backups"] {
  const { backups } = installation;
  const title = texts.say("backups.title");
  if (backups.failure !== null) {
    const hint = texts.say("home.backups-failed", { count: backups.failure.nights });
    const restore = pages.has(PATHS.restore) ? lead(texts.say("backups.restore-one"), PATHS.restore) : null;
    return { title, hint, action: restore ?? backUpNow(backups, texts, "plain") };
  }
  const tonight = backups.next !== null && isTonight(backups.next, present);
  const none = texts.say(tonight ? "home.first-tonight" : "home.no-backup");
  const hint = backups.last === null ? none : texts.say("home.backups-kept", { folder: folderName(backups.folder, texts) });
  return { title, hint, action: backUpNow(backups, texts, "plain") };
}

function peopleCard(pages: Pages, texts: Texts): HomeView["people"] {
  if (!pages.has(PATHS.people)) return null;
  return { title: texts.say("people.title"), hint: texts.say("home.people-hint"), to: PATHS.people, action: pages.has(PATHS.invite) ? lead(texts.say("home.invite"), PATHS.invite) : null };
}

/** The tasks of "Other tasks" that this version has. */
function otherHint(pages: Pages, texts: Texts): string {
  const words = [
    texts.say("home.other-report"),
    ...(pages.has(PATHS.keys) ? [texts.say("home.other-keys")] : []),
    ...(pages.has(PATHS.pause) ? [texts.say("home.other-pause")] : []),
    texts.say("home.other-uninstall"),
  ];
  return words.join(", ");
}

function entries(installation: Installation, known: boolean, pages: Pages, texts: Texts): readonly Entry[] {
  const { services, certificate, version } = installation;
  const works = count(services, "works");
  const paused = count(services, "paused");
  const state = paused === 0 ? texts.say("home.services-hint", { works, all: services.length }) : texts.say("pause.services-hint", { paused, works });
  const address = certificate === "current" ? texts.say("home.certificate-current") : texts.say("state.attention");
  return [
    { key: "address", to: PATHS.address, title: texts.say("address.title"), hint: address },
    { key: "services", to: PATHS.services, title: texts.say("services.title"), hint: known ? state : "" },
    { key: "record", to: PATHS.record, title: texts.say("record.title"), hint: texts.say("home.record-hint") },
    { key: "versions", to: PATHS.versions, title: texts.say("versions.title"), hint: texts.say("home.versions-hint", { version }) },
    { key: "other", to: PATHS.other, title: texts.say("other.title"), hint: otherHint(pages, texts) },
  ];
}

/** What the first screen says; `lost`, whether the connection with `ornis` is cut. */
export function homeView(installation: Installation, lost: boolean, present: Present, pages: Pages, texts: Texts): HomeView {
  const notices = installation.notices.map((notice) => noticeView(notice, installation.backups, pages, texts));
  const known = !lost && installation.services.length > 0 && age(installation.checked, present) < RECENT;
  const head = known ? (notices.find((notice) => notice.severe) ?? null) : null;
  const { task } = installation;
  return {
    ...(known ? headline(installation, head, present, texts) : unknown(installation, present, texts)),
    head,
    pause: known ? pauseView(installation, present, texts) : null,
    figures: figures(installation, known, present, texts),
    running: task === null ? null : { title: taskTitle(task, texts), progress: progressOf(task, texts), to: taskPath(task.task) },
    notices: notices.filter((notice) => notice !== head),
    backups: backupsCard(installation, present, pages, texts),
    people: peopleCard(pages, texts),
    entries: entries(installation, known, pages, texts),
  };
}
