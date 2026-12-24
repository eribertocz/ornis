/** What an error says: what happened, what to do, and its code beside the text (EXP-4.1). */

import type { Problem } from "../../generated/interface";
import type { OrderOutcome } from "../client/client";
import { command, lead, type Action, type Command } from "./command";
import { PATHS, taskPath } from "./pages";
import { taskName } from "./task-name";
import { isTextKey, type Run, type Texts } from "./texts";
import { hourOf } from "./time";

/** An error, ready to be drawn. */
export interface ProblemView {
  readonly tone: "negative" | "warning";
  readonly icon: "circle-alert" | "clock";
  readonly happened: string;
  readonly why: string;
  readonly steps: readonly (readonly Run[])[];
  readonly actions: readonly Action[];
  readonly code: string;
  /** The identifier that finds the cause in the diagnostic report (ARC-4.1). */
  readonly identifier: string;
  /** The technical cause, for whoever helps: it goes last, because it may be in another language. */
  readonly detail?: string;
}

/** A title has no full stop. */
const asTitle = (sentence: string): string => sentence.replace(/\.$/, "");

const plain = (text: string): readonly Run[] => [{ text, strong: false }];

const again = (repeat: Command | null, texts: Texts): readonly Action[] =>
  repeat === null ? [] : [command(texts.say("console.order.try-again"), repeat, "primary")];

/** Another task holds the lock (ADM-7.1): the most useful way out is to see it. */
function busyView(problem: Problem, repeat: Command | null, texts: Texts): ProblemView | null {
  const task = problem.task;
  if (task === undefined) return null;
  const time = task.expected_end === null ? "—" : texts.say("app.moment", { moment: hourOf(task.expected_end), zone: task.zone });
  return {
    tone: "warning",
    icon: "clock",
    happened: asTitle(texts.say("error.busy.happened", { task: taskName(task.kind, texts), time })),
    why: texts.say("busy.why"),
    steps: [plain(texts.say("error.busy.next"))],
    actions: [lead(texts.say("home.see-task"), taskPath(task.task), "primary"), ...(repeat === null ? [] : [command(texts.say("app.try-again"), repeat)])],
    code: problem.code ?? "",
    identifier: "",
  };
}

/** An error of the server. A key without a text here gives the general one, never an empty page. */
export function problemView(problem: Problem | null, repeat: Command | null, texts: Texts): ProblemView {
  const busy = problem?.code === "ORN_ADM_BUSY" ? busyView(problem, repeat, texts) : null;
  if (busy !== null) return busy;
  const key = problem?.text ?? "";
  const [happened, next] = [`${key}.happened`, `${key}.next`];
  const known = isTextKey(happened) && isTextKey(next);
  const values = problem?.parameters ?? {};
  return {
    tone: "negative",
    icon: "circle-alert",
    happened: asTitle(known ? texts.say(happened, values) : texts.say("console.error.unknown.happened")),
    why: "",
    steps: [known ? texts.runs(next, values) : plain(texts.say("console.error.unknown.next"))],
    actions: [...again(repeat, texts), lead(texts.say("other.report"), PATHS.report)],
    code: problem?.code ?? "",
    identifier: problem?.identifier ?? "",
  };
}

/** The record changed while the person was reading it: nothing was reviewed (ADM-6.6). */
export function recordChanged(problem: Problem | null, texts: Texts): ProblemView {
  const [happened = "", step = ""] = texts.sentences("console.record.changed");
  const view = problemView(problem, null, texts);
  return { ...view, tone: "warning", happened: asTitle(happened), steps: [plain(step)], actions: [] };
}

/** Why an order did nothing; null when it did, or when the whole page changes. */
export function orderProblem(outcome: OrderOutcome, repeat: Command | null, texts: Texts): ProblemView | null {
  if (outcome.kind === "problem") return problemView(outcome.problem, repeat, texts);
  if (outcome.kind === "absent") return problemView(null, repeat, texts);
  if (outcome.kind !== "never-arrived") return null;
  const [happened = "", nothing = ""] = texts.sentences("console.order.not-arrived");
  return {
    tone: "warning",
    icon: "circle-alert",
    happened: asTitle(happened),
    why: nothing,
    steps: [],
    actions: again(repeat, texts),
    code: "",
    identifier: "",
  };
}
