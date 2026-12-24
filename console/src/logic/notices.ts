/** What a lasting notice says and where its button leads (NTC-1). */

import type { BackupSummary, Notice } from "../../generated/interface";
import { backUpNow, folderName } from "./backups";
import { command, lead, type Action } from "./command";
import { PATHS, pathOfPlace } from "./pages";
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
  readonly action: Action;
  /** How it is closed; null for a severe one, which only its solution ends (NTC-1.4). */
  readonly close: Action | null;
}

const CAUSES = {
  folder_absent: ["failure.folder-absent", "failure.folder-absent-next"],
  space: ["failure.space", "failure.space-next"],
  incomplete: ["failure.incomplete", "failure.other-next"],
  other: [null, "failure.other-next"],
} as const;

/** The nights without a backup, with their cause and the exact step (NTC-1.5). */
function backupNotice(notice: Notice, summary: BackupSummary, texts: Texts): NoticeView {
  const { cause, nights } = summary.failure ?? { cause: "other", nights: notice.count };
  const [why, step] = CAUSES[cause];
  const folder = folderName(summary.folder, texts);
  return {
    key: notice.notice,
    severe: true,
    title: texts.say("notices.backup-failed-title"),
    why: [
      why === null
        ? texts.say("failure.nights", { count: nights })
        : texts.say("failure.nights-cause", { count: nights, cause: texts.say(why, { folder }) }),
    ],
    step: texts.say(step),
    action: backUpNow(summary, texts, "primary"),
    close: null,
  };
}

/** The button bears the title of the page where the notice is solved (NTC-1.3). */
function solve(notice: Notice, texts: Texts): Action {
  const to = pathOfPlace(notice.place);
  const labels = {
    [PATHS.backups]: "backups.title",
    [PATHS.people]: "people.title",
    [PATHS.address]: "address.title",
    [PATHS.versions]: "versions.title",
    [PATHS.record]: "record.title",
    [PATHS.seals]: "backups.seals",
    [PATHS.passkey]: "notices.second-passkey-do",
  } as const;
  const label = Object.entries(labels).find(([path]) => path === to)?.[1] ?? "services.title";
  return lead(texts.say(label), to, "primary");
}

function closing(notice: Notice, texts: Texts): Action | null {
  if (notice.severity === "severe") return null;
  const answer = notice.refusable ? "not_wanted" : "closed";
  const label = texts.say(notice.refusable ? "notices.not-wanted" : "app.close-notice");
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
export function noticeView(notice: Notice, summary: BackupSummary, texts: Texts): NoticeView {
  if (BACKUP_FAILED.includes(notice.text) && notice.severity === "severe") return backupNotice(notice, summary, texts);
  const [title = "", ...rest] = sentencesOf(notice, texts);
  const repeated = notice.count > 1 ? [texts.say("notices.count", { count: notice.count })] : [];
  return {
    key: notice.notice,
    severe: notice.severity === "severe",
    title: asTitle(title),
    why: [...rest, ...repeated],
    step: "",
    action: solve(notice, texts),
    close: closing(notice, texts),
  };
}
