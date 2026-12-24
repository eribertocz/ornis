/**
 * What the first screen says (ADM-2.1): "Everything works" and the last backup, and what needs
 * attention only when something does.
 */

import type { Installation, ServiceState } from "../../generated/interface";
import { backUpNow, folderName, lastBackup, nextBackup, type Figure } from "./backups";
import { lead, type Action } from "./command";
import { noticeView, type NoticeView } from "./notices";
import { PATHS, taskPath, type Pages, type Path } from "./pages";
import { progressOf, taskTitle, type Progress } from "./task";
import type { Texts } from "./texts";
import { ago, type Present } from "./time";

/** An entry that leads to a page. */
export interface Entry {
  readonly key: "address" | "services" | "record" | "versions" | "other";
  readonly to: Path;
  readonly title: string;
  readonly hint: string;
}

/** The task that is running, seen from the first screen. */
export interface RunningView {
  readonly title: string;
  readonly progress: Progress;
  readonly to: Path;
}

/** The first screen. */
export interface HomeView {
  readonly state: "ok" | "attention" | "bad";
  readonly title: string;
  readonly lead: string;
  /** The severe notice that takes the head of the page. */
  readonly head: NoticeView | null;
  /** The way to the services, when one of them is the news. */
  readonly solve: Action | null;
  readonly figures: readonly Figure[];
  readonly running: RunningView | null;
  readonly notices: readonly NoticeView[];
  readonly backups: { readonly hint: string; readonly action: Action };
  /** The card of the people, once its page exists (ADM-2.5). */
  readonly people: { readonly to: Path; readonly action: Action | null } | null;
  readonly entries: readonly Entry[];
}

/** The wait until the next read, in milliseconds: shorter while the progress of a task is in sight. */
export const rhythmOf = (installation: Installation): number => (installation.task === null ? 30_000 : 5_000);

const count = (services: readonly ServiceState[], state: ServiceState["state"]): number =>
  services.filter((service) => service.state === state).length;

/** The strongest thing on the page: a severe notice, then the services, then that all is well. */
function headline(installation: Installation, head: NoticeView | null, present: Present, texts: Texts): Pick<HomeView, "state" | "title" | "lead" | "solve"> {
  const checked = texts.say("home.checked", { ago: ago(installation.checked, present, texts) });
  const down = count(installation.services, "down");
  const slow = count(installation.services, "attention");
  const solve = lead(texts.say("services.title"), PATHS.services, "primary");
  if (head !== null) {
    const dashboards = installation.services.find((service) => service.service === "ceyx");
    const calm = dashboards?.state === "works";
    return { state: "bad", title: head.title, lead: texts.say(calm ? "home.severe-dashboards-work" : "home.severe"), solve: null };
  }
  if (down > 0) return { state: "bad", title: down === 1 ? texts.say("console.services.one-down") : texts.say("console.services.some-down", { count: down }), lead: checked, solve };
  if (slow > 0) return { state: "attention", title: slow === 1 ? texts.say("console.services.one-attention") : texts.say("console.services.some-attention", { count: slow }), lead: checked, solve };
  return { state: "ok", title: texts.say("home.works"), lead: checked, solve: null };
}

function figures(installation: Installation, present: Present, texts: Texts): readonly Figure[] {
  const { services, backups, people } = installation;
  const works = count(services, "works");
  return [
    lastBackup(backups, present, texts, texts.say("home.last-backup")),
    nextBackup(backups, present, texts, texts.say("home.next-backup")),
    { name: texts.say("home.people"), value: String(people.active), detail: texts.say("home.administrators", { count: people.administrators }), tone: "plain" },
    { name: texts.say("home.services"), value: texts.say("home.services-count", { works, all: services.length }), detail: texts.say("home.services-work"), tone: "plain" },
  ];
}

function backupsCard(installation: Installation, pages: Pages, texts: Texts): HomeView["backups"] {
  const { backups } = installation;
  if (backups.failure !== null) {
    const hint = texts.say("home.backups-failed", { count: backups.failure.nights });
    const restore = pages.has(PATHS.restore) ? lead(texts.say("backups.restore-one"), PATHS.restore) : null;
    return { hint, action: restore ?? backUpNow(backups, texts, "plain") };
  }
  const hint = backups.last === null ? texts.say("home.first-tonight") : texts.say("home.backups-kept", { folder: folderName(backups.folder, texts) });
  return { hint, action: backUpNow(backups, texts, "plain") };
}

function peopleCard(pages: Pages, texts: Texts): HomeView["people"] {
  if (!pages.has(PATHS.people)) return null;
  return { to: PATHS.people, action: pages.has(PATHS.invite) ? lead(texts.say("home.invite"), PATHS.invite) : null };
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

function entries(installation: Installation, pages: Pages, texts: Texts): readonly Entry[] {
  const { services, certificate, version } = installation;
  const works = count(services, "works");
  const address = certificate === "current" ? texts.say("home.certificate-current") : texts.say("state.attention");
  return [
    { key: "address", to: PATHS.address, title: texts.say("address.title"), hint: address },
    { key: "services", to: PATHS.services, title: texts.say("services.title"), hint: texts.say("home.services-hint", { works, all: services.length }) },
    { key: "record", to: PATHS.record, title: texts.say("record.title"), hint: texts.say("home.record-hint") },
    { key: "versions", to: PATHS.versions, title: texts.say("versions.title"), hint: texts.say("home.versions-hint", { version }) },
    { key: "other", to: PATHS.other, title: texts.say("other.title"), hint: otherHint(pages, texts) },
  ];
}

/** What the first screen says. */
export function homeView(installation: Installation, present: Present, pages: Pages, texts: Texts): HomeView {
  const notices = installation.notices.map((notice) => noticeView(notice, installation.backups, pages, texts));
  const head = notices.find((notice) => notice.severe) ?? null;
  const { task } = installation;
  return {
    ...headline(installation, head, present, texts),
    head,
    figures: figures(installation, present, texts),
    running: task === null ? null : { title: taskTitle(task, texts), progress: progressOf(task, texts), to: taskPath(task.task) },
    notices: notices.filter((notice) => notice !== head),
    backups: backupsCard(installation, pages, texts),
    people: peopleCard(pages, texts),
    entries: entries(installation, pages, texts),
  };
}
