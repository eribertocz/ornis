/** What a lasting notice says and where its button leads (NTC-1). */

import type { BackupSummary, Installation, Notice } from "../../generated/interface";
import { backUpNow, folderName } from "./backups";
import { command, lead, type Action } from "./command";
import { PATHS, pathOfPlace, type Pages } from "./pages";
import { isTextKey, type Texts } from "./texts";

const BACKUP_FAILED = ["notice.backup-failed", "notice.backup-folder-absent"];
const SECOND_PASSKEY = "notice.second-passkey";

/** A notice, ready to be drawn. */
export interface NoticeView {
  readonly key: string;
  readonly severe: boolean;
  readonly title: string;
  readonly why: readonly string[];
  /** What to do, when the title does not say it. */
  readonly step: string;
  /** Null while the page where it is solved does not exist (ADM-2.5). */
  readonly action: Action | null;
  /** How it is closed; null for a severe one, which only its solution ends (NTC-1.4), unless that is its review. */
  readonly close: Action | null;
}

const CAUSES = {
  folder_absent: ["failure.folder-absent", "failure.folder-absent-next"],
  space: ["console.backup.failed.room", "console.backup.failed.room.next"],
  incomplete: ["console.backup.failed.check", "console.backup.failed.next"],
  other: [null, "console.backup.failed.next"],
} as const;

/** How many nights, and why. The sentence of a disk that is not there already says the nights. */
function reasons(cause: keyof typeof CAUSES, nights: number, folder: string, texts: Texts): readonly string[] {
  const why = CAUSES[cause][0];
  if (why === "failure.folder-absent") {
    return [nights > 1 ? texts.say(why, { count: nights, folder }) : texts.say("console.backup.failed.folder", { folder })];
  }
  const count = nights > 1 ? [texts.say("console.backup.failed.nights", { count: nights })] : [];
  return why === null ? count : [...count, texts.say(why, { folder })];
}

/** The nights without a backup, with their cause and the exact step (NTC-1.5). */
function backupNotice(notice: Notice, summary: BackupSummary, texts: Texts): NoticeView {
  const { cause, nights } = summary.failure ?? { cause: "other", nights: notice.count };
  return {
    key: notice.notice,
    severe: true,
    title: texts.say("notices.backup-failed-title"),
    why: reasons(cause, nights, folderName(summary.folder, texts), texts),
    step: texts.say(CAUSES[cause][1]),
    action: backUpNow(summary, texts, "primary"),
    close: null,
  };
}

/** The button bears the title of the page where the notice is solved (NTC-1.3). */
function solve(notice: Notice, pages: Pages, texts: Texts): Action | null {
  const to = pathOfPlace(notice.place);
  if (!pages.has(to)) return null;
  const labels = {
    [PATHS.backups]: "backups.title",
    [PATHS.people]: "people.title",
    [PATHS.address]: "address.title",
    [PATHS.names]: "names.title",
    [PATHS.versions]: "versions.title",
    [PATHS.record]: "record.title",
    [PATHS.seals]: "backups.seals",
    [PATHS.passkey]: "notices.second-passkey-do",
  } as const;
  const label = Object.entries(labels).find(([path]) => path === to)?.[1] ?? "services.title";
  return lead(texts.say(label), to, "primary");
}

function closing(notice: Notice, texts: Texts): Action | null {
  // What only a person can settle, once it found out who did it (IDP-4.11, BKP-2.11).
  if (notice.reviewable) return command(texts.say("console.record.review"), { do: "answer-notice", notice: notice.notice, answer: "reviewed" });
  if (notice.severity === "severe") return null;
  const answer = notice.refusable ? "not_wanted" : "closed";
  const refusal = notice.text === SECOND_PASSKEY ? "notices.not-wanted-passkey" : "console.notice.not-wanted";
  const label = texts.say(notice.refusable ? refusal : "console.notice.close");
  return command(label, { do: "answer-notice", notice: notice.notice, answer }, "ghost");
}

/** A title has no full stop. */
const asTitle = (sentence: string): string => sentence.replace(/\.$/, "");

function sentencesOf(notice: Notice, texts: Texts): readonly string[] {
  if (notice.text === SECOND_PASSKEY) return [texts.say("notices.second-passkey-title"), texts.say("notices.second-passkey-why")];
  // A key of a later version: the page still says that something needs attention, and where.
  if (!isTextKey(notice.text)) return [texts.say("state.attention")];
  return texts.sentences(notice.text, notice.parameters);
}

/** What a notice says. */
export function noticeView(notice: Notice, summary: BackupSummary, pages: Pages, texts: Texts): NoticeView {
  if (BACKUP_FAILED.includes(notice.text) && notice.severity === "severe") return backupNotice(notice, summary, texts);
  const [title = "", ...rest] = sentencesOf(notice, texts);
  const repeated = notice.count > 1 ? [texts.say("console.notice.count", { count: notice.count })] : [];
  return {
    key: notice.notice,
    severe: notice.severity === "severe",
    title: asTitle(title),
    why: [...rest, ...repeated],
    step: "",
    action: solve(notice, pages, texts),
    close: closing(notice, texts),
  };
}

/** The refusal of the second passkey, for its own page; null when nothing recommends it now. */
export function refusePasskey({ notices }: Installation, texts: Texts): Action | null {
  const notice = notices.find(({ text, refusable }) => text === SECOND_PASSKEY && refusable);
  return notice === undefined ? null : closing(notice, texts);
}
