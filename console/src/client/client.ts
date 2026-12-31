/**
 * The client of the HTTP interface (ARC-3.1). Reads may be repeated. An order is sent once: when its
 * answer does not arrive, the client asks what became of it and never sends it again by itself.
 */

import { OPERATIONS, SHAPES, type Problem, type Schemas, type Task } from "../../generated/interface";
import { fits } from "./shape";
import type { Answer, Surroundings } from "./surroundings";

type Operations = typeof OPERATIONS;

/** The operations that read. */
export type ReadName = {
  [Name in keyof Operations]: Operations[Name] extends { method: "GET"; answer: string } ? Name : never;
}[keyof Operations];

/** The operations that change something. */
export type OrderName = {
  [Name in keyof Operations]: Operations[Name] extends { method: "GET" } ? never : Name;
}[keyof Operations];

/** What an order answers besides a task: for some, what is shown once and kept nowhere. */
export type GivenBy<Name extends OrderName> = Operations[Name]["answer"] extends keyof Schemas ? Schemas[Operations[Name]["answer"]] : null;

/** What a read answers. */
export type AnswerOf<Name extends ReadName> = Schemas[Operations[Name]["answer"] & keyof Schemas];

/** The reads of a page: their answer says the clock of the installation. */
export type PageRead = { [Name in ReadName]: AnswerOf<Name> extends { clock: unknown } ? Name : never }[ReadName];

/** Why a read gave nothing. */
export type ReadFailure =
  /** No answer arrived, or one that the console does not understand. */
  | { readonly kind: "unreachable" }
  | { readonly kind: "signed-out"; readonly reason: NonNullable<Problem["session"]> }
  | { readonly kind: "not-allowed" }
  | { readonly kind: "absent" }
  | { readonly kind: "problem"; readonly problem: Problem | null };

/** What a read gave. */
export type ReadOutcome<Value> = { readonly kind: "answer"; readonly value: Value } | ReadFailure;

/** What became of an order. */
export type OrderOutcome<Given = unknown> =
  /** `given` is absent when nothing is answered, and when the answer was lost: `ornis` never gives it twice. */
  | { readonly kind: "done"; readonly given?: Given }
  | { readonly kind: "task"; readonly task: string }
  | { readonly kind: "confirm" }
  /** It never reached `ornis`: nothing changed. */
  | { readonly kind: "never-arrived" }
  | Exclude<ReadFailure, { kind: "unreachable" }>;

/** What a request needs besides its operation. */
export interface Details {
  /** The values of the braces of the path. */
  readonly path?: Readonly<Record<string, string>>;
  readonly query?: Readonly<Record<string, string>>;
  readonly body?: unknown;
  /** Whether the page asks by itself: then it is no use of the session (ADM-1.4). */
  readonly background?: boolean;
}

const PATIENCE = 10_000;
const PATIENCE_FOR_A_REPORT = 60_000;
/** The wait between two attempts while the connection is lost, in milliseconds. */
export const RETRY = 5_000;
const CONFIRMATION = "ORN_ACS_CONFIRMATION_REQUIRED";

function addressOf(template: string, details: Details): string {
  const path = template.replaceAll(/\{([a-z]+)\}/g, (_, name: string) => encodeURIComponent(details.path?.[name] ?? ""));
  const query = new URLSearchParams(details.query).toString();
  return query === "" ? path : `${path}?${query}`;
}

const problemOf = (answer: Answer): Problem | null =>
  fits(answer.body, SHAPES.Problem) ? (answer.body as Problem) : null;

function failureOf(answer: Answer): ReadFailure {
  const problem = problemOf(answer);
  if (answer.status === 401) return { kind: "signed-out", reason: problem?.session ?? "absent" };
  if (answer.status === 403 && (problem === null || problem.code === null)) return { kind: "not-allowed" };
  if (answer.status === 404) return { kind: "absent" };
  return { kind: "problem", problem };
}

const succeeded = (answer: Answer): boolean => answer.status >= 200 && answer.status < 300;

/** The client. It holds the token of the session in memory, and nowhere else. */
export class Client {
  private token = "";

  constructor(private readonly surroundings: Surroundings) {}

  /** Keeps the token that every order carries (ADM-1.4). */
  useToken(token: string): void {
    this.token = token;
  }

  /** The address of the events of a task. */
  eventsOf(task: string): string {
    return addressOf(OPERATIONS.watchTask.path, { path: { task } });
  }

  /** Reads. */
  async read<Name extends ReadName>(name: Name, details: Details = {}): Promise<ReadOutcome<AnswerOf<Name>>> {
    const operation = OPERATIONS[name];
    const patience = name === "getDiagnosticReport" ? PATIENCE_FOR_A_REPORT : PATIENCE;
    const headers: Record<string, string> = details.background === true ? { "Ornis-Background": "1" } : {};
    let answer: Answer;
    try {
      answer = await this.surroundings.send({ method: "GET", path: addressOf(operation.path, details), headers, body: undefined, patience });
    } catch {
      return { kind: "unreachable" };
    }
    if (!succeeded(answer)) return failureOf(answer);
    if (!fits(answer.body, SHAPES[operation.answer])) return { kind: "unreachable" };
    return { kind: "answer", value: answer.body as AnswerOf<Name> };
  }

  /**
   * Gives an order. `lost` is told when the connection goes, and when it is back; the outcome comes
   * once `ornis` has one.
   */
  async order<Name extends OrderName>(name: Name, details: Details = {}, lost: (isLost: boolean) => void = () => undefined): Promise<OrderOutcome<GivenBy<Name>>> {
    const operation = OPERATIONS[name];
    const order = this.surroundings.identifier();
    const headers = { "Ornis-Session": this.token, "Ornis-Order": order };
    let answer: Answer;
    try {
      answer = await this.surroundings.send({ method: operation.method, path: addressOf(operation.path, details), headers, body: details.body, patience: PATIENCE });
    } catch {
      lost(true);
      return this.settle(order, lost);
    }
    if (!succeeded(answer)) return refusalOf(answer);
    if (operation.answer === null) return { kind: "done" };
    if (!fits(answer.body, SHAPES[operation.answer])) return this.settle(order, lost);
    if (operation.answer === "Task") return { kind: "task", task: (answer.body as Task).task };
    return { kind: "done", given: answer.body as GivenBy<Name> };
  }

  /**
   * Asks what became of an order, while there is no answer or it is still being handled. The page
   * asks by itself, so it is no use of the session (ADM-1.4).
   */
  private async settle(order: string, lost: (isLost: boolean) => void): Promise<OrderOutcome<never>> {
    for (;;) {
      const outcome = await this.read("getOrder", { path: { order }, background: true });
      if (outcome.kind === "answer") {
        lost(false);
        const { state, task, problem } = outcome.value;
        if (state === "unknown") return { kind: "never-arrived" };
        if (state === "refused") return refusalOf({ status: problem?.status ?? 0, body: problem ?? undefined });
        if (state === "accepted") return task === null ? { kind: "done" } : { kind: "task", task };
      }
      if (outcome.kind === "signed-out" || outcome.kind === "not-allowed") return outcome;
      await new Promise<void>((resolve) => this.surroundings.after(RETRY, resolve));
    }
  }
}

function refusalOf(answer: Answer): OrderOutcome<never> {
  const failure = failureOf(answer);
  if (failure.kind === "unreachable") return { kind: "problem", problem: null };
  if (failure.kind === "problem" && failure.problem?.code === CONFIRMATION) return { kind: "confirm" };
  return failure;
}
