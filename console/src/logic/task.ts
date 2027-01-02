/** What the page of a task says: progress, lost connection, end and interruption (ARC-3.3). */

import type { Task, TaskStep } from "../../generated/interface";
import { folderName } from "./backups";
import { lead, type Action } from "./command";
import { PATHS, type Path } from "./pages";
import { problemView, type ProblemView } from "./problem";
import type { Mark } from "./services";
import { taskName } from "./task-name";
import { isTextKey, type Run, type TextKey, type Texts } from "./texts";
import { fullMoment, hourWithZone, type Present } from "./time";

const MARKS = { waiting: "waiting", running: "running", done: "ok", attention: "attention", failed: "bad" } as const;
const BACKUP_TITLES = ["progress.title.backup", "progress.title.backup.finished", "progress.title.backup.failed"] as const;
const RESTORE_TITLES = ["restore.title.running", "restore.done", "restore.title.failed"] as const;
const TITLES = ["console.task.title.running", "console.task.title.finished", "console.task.title.failed"] as const;
const NEARLY = 20;
const MINUTE = 60;

/** One step of the list. */
export interface StepView {
  readonly key: string;
  readonly mark: Mark;
  readonly state: string;
  readonly title: string;
  readonly detail: string;
}

/** How far the task is. */
export interface Progress {
  /** From 0 to 1. */
  readonly part: number;
  readonly label: string;
  readonly step: string;
  readonly left: string;
}

/** The kinds with sentences of their own. */
const isBackup = (task: Task): boolean => task.kind === "backup";
export const isRestore = (task: Task): boolean => task.kind === "restore" || task.kind === "restore_undo";

/** An undo is a restore of the archive, with its same steps (BKP-5.5). */
const stepsOf = (kind: string): string => (kind === "restore_undo" ? "restore" : kind);

/** The steps, with their names; none when this version does not know them all. */
export function stepViews(kind: string, steps: readonly TaskStep[], texts: Texts): readonly StepView[] {
  const known = steps.every(({ step }) => isTextKey(`step.${stepsOf(kind)}.${step}`));
  if (!known) return [];
  return steps.map(({ step, state, parameters }) => {
    const name = `step.${stepsOf(kind)}.${step}`;
    // Until it ends, a step says what it will do; what it did, only then.
    const words = `${name}.${state === "running" ? "waiting" : state}`;
    return {
      key: step,
      mark: MARKS[state],
      state: texts.say(`step.state.${state}`),
      title: isTextKey(name) ? texts.say(name) : step,
      detail: isTextKey(words) && hasValues(words, parameters, texts) ? texts.say(words, parameters) : "",
    };
  });
}

/** Whether every placeholder of a text has its value, so that no brace is shown. */
function hasValues(key: TextKey, parameters: TaskStep["parameters"], texts: Texts): boolean {
  return texts.names(key).every((name) => Object.hasOwn(parameters, name));
}

function timeLeft(task: Task, texts: Texts): string {
  if (task.state !== "running" || task.seconds_left === null) return "";
  if (task.seconds_left < NEARLY) return texts.say("progress.almost");
  return texts.say("progress.left", { minutes: Math.max(1, Math.round(task.seconds_left / MINUTE)) });
}

/** How far the task is, by its steps that ended. */
export function progressOf(task: Task, texts: Texts): Progress {
  const all = task.steps.length;
  const ended = task.steps.filter(({ state }) => state === "done" || state === "attention").length;
  const part = task.state === "finished" || all === 0 ? Number(task.state === "finished") : ended / all;
  return {
    part,
    label: texts.say(isBackup(task) ? "progress.bar.backup" : "progress.bar.other"),
    step: all === 0 ? "" : texts.say("progress.step", { step: Math.min(ended + 1, all), all }),
    left: timeLeft(task, texts),
  };
}

/** The title and the words of the page of a task that asks something, or that has a page of its own. */
function ownHead(task: Task, texts: Texts): { readonly title: string; readonly lead: string } | null {
  if (task.kind === "devices") return { title: texts.say("devices.title"), lead: texts.say("devices.lead") };
  if (task.state === "running" && task.question !== null) {
    return { title: texts.say(`restore.${task.question}.title`), lead: texts.say(`restore.${task.question}.lead`) };
  }
  const last = task.last_step;
  if (last !== undefined) return { title: texts.say("uninstall.last-step.title"), lead: texts.say("uninstall.last-step.body", { folder: folderName(last.folder, texts) }) };
  if (task.kind === "keys" && task.state === "finished") return { title: texts.say("keys.done"), lead: texts.say("keys.done-lead") };
  return null;
}

/** The title of a task: what is being done, or how it ended. */
export function taskTitle(task: Task, texts: Texts): string {
  const values = { task: taskName(task.kind, texts) };
  const [running, finished, failed] = isBackup(task) ? BACKUP_TITLES : isRestore(task) ? RESTORE_TITLES : TITLES;
  if (task.state === "running") return texts.say(running, values);
  return texts.say(task.state === "finished" ? finished : failed, values);
}

function whoBegan(task: Task, present: Present, texts: Texts): string {
  if (task.started === null) {
    // Nobody knows when it began: the page says only who did it.
    if (task.started_by === null) return texts.say("console.task.begun-by-ornis");
    if (task.started_by.you) return texts.say("console.task.begun-by-you");
    return texts.say("console.task.begun-by-person", { name: task.started_by.name });
  }
  const moment = hourWithZone(task.started, present, texts);
  if (task.started_by === null) return texts.say("console.task.started-by-ornis", { moment });
  if (task.started_by.you) return texts.say("console.task.started-by-you", { moment });
  return texts.say("console.task.started-by-person", { name: task.started_by.name, moment });
}

function leadOf(task: Task, present: Present, texts: Texts): string {
  if (task.state === "running" || task.ended === null) return whoBegan(task, present, texts);
  const moment = fullMoment(task.ended, present.clock.zone, texts);
  if (task.backup === null) return moment;
  const size = texts.say("progress.backup-size", { size: texts.size(task.backup.bytes), folder: folderName(task.backup.folder, texts) });
  return `${moment}, ${size}`;
}

/** The outcome of a task that an interruption cut (PRC-7.2), or of one that failed. */
function outcomeOf(task: Task, texts: Texts): ProblemView | null {
  if (task.state === "failed") return problemView(task.problem, null, texts);
  if (task.state !== "unsettled") return null;
  const values = { task: taskName(task.kind, texts) };
  return {
    tone: "negative",
    icon: "circle-alert",
    happened: texts.say("task.unsettled.happened", values).replace(/\.$/, ""),
    why: "",
    steps: [texts.runs("task.unsettled.next", values)],
    actions: [lead(texts.say("other.report"), PATHS.report)],
    code: "",
    identifier: "",
  };
}

/** What the page promises meanwhile, or adds at the end. */
function promiseOf(task: Task, texts: Texts): string {
  if (task.state === "undone") return "";
  if (task.state === "finished") return isBackup(task) ? texts.say("progress.backup-test") : "";
  if (task.state !== "running") return "";
  const close = texts.say(isBackup(task) ? "progress.close-backup" : "console.task.close-page");
  // What a person does meanwhile on that computer is lost if the task is undone (PRC-7.8).
  if (task.wait) return `${texts.say("task.wait")} ${close}`;
  return task.pauses ? close : `${close} ${texts.say("progress.dashboards-work")}`;
}

function interruption(task: Task, texts: Texts): string {
  const values = { task: taskName(task.kind, texts) };
  if (task.state === "undone") return texts.say("task.undone", values);
  // Before the services open, a step that fails puts back what was there (BKP-5.7).
  if (task.state === "failed" && isRestore(task)) return texts.say("restore.as-before");
  return task.state === "finished" && task.interrupted ? texts.say("task.finished", values) : "";
}

/** The page of a kind of task: where it was begun, and where it leads back. */
export function originOf(kind: string, texts: Texts): { readonly title: string; readonly to: Path } {
  if (kind === "backup") return { title: texts.say("backups.title"), to: PATHS.backups };
  if (kind === "devices") return { title: texts.say("address.title"), to: PATHS.address };
  if (kind === "restore" || kind === "restore_undo") return { title: texts.say("restore.title"), to: PATHS.restore };
  if (kind === "keys") return { title: texts.say("other.keys"), to: PATHS.keys };
  if (kind === "uninstall") return { title: texts.say("other.title"), to: PATHS.other };
  if (kind === "service_start") return { title: texts.say("services.title"), to: PATHS.services };
  return { title: texts.say("home.title"), to: PATHS.home };
}

/** The page of a task. */
export interface TaskView {
  readonly title: string;
  readonly lead: string;
  readonly ended: boolean;
  readonly good: boolean;
  readonly progress: Progress;
  readonly settled: string;
  readonly interruption: string;
  readonly steps: readonly StepView[];
  readonly promise: string;
  readonly problem: ProblemView | null;
  readonly back: Action;
  readonly origin: { readonly title: string; readonly to: Path };
}

/** The step that is left on the computer of Ornis after the last backup (ADM-8.1). Its command, on Linux, goes under it. */
export const lastStep = (system: "windows" | "linux", texts: Texts): string => texts.say(`uninstall.last-step.${system}`, { command: "" }).trim();

/** What the page says. */
export function taskView(task: Task, present: Present, texts: Texts): TaskView {
  const origin = originOf(task.kind, texts);
  const good = task.state === "finished";
  return {
    ...(ownHead(task, texts) ?? { title: taskTitle(task, texts), lead: leadOf(task, present, texts) }),
    ended: task.state !== "running",
    good,
    progress: progressOf(task, texts),
    settled: good ? texts.say(isBackup(task) ? "progress.backup-kept" : "progress.done") : "",
    interruption: interruption(task, texts),
    steps: stepViews(task.kind, task.steps, texts),
    promise: promiseOf(task, texts),
    problem: outcomeOf(task, texts),
    back: lead(texts.say("progress.back", { page: origin.title }), origin.to),
    origin,
  };
}

/** The page of a task whose connection was lost: the last thing known stays in sight. */
export interface LostView {
  readonly title: string;
  readonly why: string;
  readonly check: readonly Run[];
  readonly lastKnown: string;
  readonly step: string;
}

/** What to look at when the connection does not come back. */
export function lostCheck(network: string | null, texts: Texts): readonly Run[] {
  return network === null ? texts.runs("lost.minute") : texts.runs("lost.minute-network", { network });
}

/** What the page says while it cannot reach `ornis`. */
export function lostView(task: Task, atAnswer: Present, network: string | null, texts: Texts): LostView {
  const all = task.steps.length;
  const { part, step } = progressOf(task, texts);
  const current = stepViews(task.kind, task.steps, texts)[Math.min(Math.round(part * all), all - 1)];
  const lowered = current === undefined ? "" : current.title.charAt(0).toLowerCase() + current.title.slice(1);
  const position = Math.min(Math.round(part * all) + 1, all);
  return {
    title: texts.say("lost.title"),
    why: texts.say(isBackup(task) ? "lost.backup" : "console.task.goes-on-retry"),
    check: lostCheck(network, texts),
    lastKnown: texts.say("console.task.last-known", { moment: hourWithZone(atAnswer.clock.now, atAnswer, texts) }),
    step: current === undefined ? step : texts.say("progress.step-named", { step: position, all, name: lowered }),
  };
}
