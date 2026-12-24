/** What the unit tests share: the examples of the document, a clock that the test moves, and a server of memory. */

import document from "../../../crates/ornis-console/openapi.json";
import type { Clock, Installation, Task } from "../../generated/interface";
import type { Answer, Listener, Request, Surroundings } from "../../src/client/surroundings";
import { Pages, PATHS } from "../../src/logic/pages";
import { Texts } from "../../src/logic/texts";
import type { Present } from "../../src/logic/time";

export const EN = new Texts("en");
export const ES = new Texts("es");
export const EVERY = new Pages(Object.values(PATHS));

type Media = Readonly<Record<string, { readonly example?: unknown }>>;
type Operation = { readonly operationId?: string; readonly responses?: Readonly<Record<string, { readonly content?: Media }>> };

/** A copy of the example of an operation of the document. */
export function example<Value>(name: string): Value {
  for (const path of Object.values(document.paths)) {
    for (const operation of Object.values(path) as readonly Operation[]) {
      if (operation.operationId !== name) continue;
      const answer = operation.responses?.["200"] ?? operation.responses?.["202"];
      return structuredClone(answer?.content?.["application/json"]?.example) as Value;
    }
  }
  throw new Error(name);
}

export const installation = (): Mutable<Installation> => example("getInstallation");
export const task = (over: Partial<Task> = {}): Task => ({ ...example<Task>("getTask"), ...over });

export const CLOCK: Clock = { now: "2026-12-23T10:43:12-04:00", zone: "America/La_Paz" };
export const PRESENT: Present = { clock: CLOCK, elapsed: 0 };

/** A value of the interface that a test changes. */
export type Mutable<Value> = Value extends readonly (infer Item)[] ? Mutable<Item>[] : Value extends object ? { -readonly [Key in keyof Value]: Mutable<Value[Key]> } : Value;

type Reply = Answer | "lost" | ((request: Request) => Answer | "lost");

/** Surroundings of memory: the test says each answer, moves the time and breaks the streams. */
export class Fake implements Surroundings {
  readonly requests: Request[] = [];
  readonly replies = new Map<string, Reply>();
  readonly streams: { path: string; listener: Listener; open: boolean }[] = [];
  private time = 0;
  private timers: { at: number; call: () => void }[] = [];
  private made = 0;
  seen = true;

  /** Answers `METHOD /path` from now on. */
  reply(what: string, reply: Reply | { readonly body: unknown }): this {
    this.replies.set(what, typeof reply === "object" && !("status" in reply) ? { status: 200, body: reply.body } : reply);
    return this;
  }

  readonly send = (request: Request): Promise<Answer> => {
    this.requests.push(request);
    const reply = this.replies.get(`${request.method} ${request.path}`);
    const answer = typeof reply === "function" ? reply(request) : reply;
    return answer === undefined || answer === "lost" ? Promise.reject(new Error("lost")) : Promise.resolve(answer);
  };

  readonly listen = (path: string, _names: readonly string[], listener: Listener): (() => void) => {
    const stream = { path, listener, open: true };
    this.streams.push(stream);
    return () => (stream.open = false);
  };

  readonly seconds = (): number => this.time / 1000;
  readonly visible = (): boolean => this.seen;
  readonly identifier = (): string => (++this.made).toString(16).padStart(32, "0");

  readonly after = (milliseconds: number, call: () => void): (() => void) => {
    const timer = { at: this.time + milliseconds, call };
    this.timers.push(timer);
    return () => (this.timers = this.timers.filter((one) => one !== timer));
  };

  /** Moves the time, with everything that was waiting for it. */
  async pass(milliseconds: number): Promise<void> {
    const until = this.time + milliseconds;
    for (;;) {
      await settle();
      const next = this.timers.filter((timer) => timer.at <= until).sort((a, b) => a.at - b.at)[0];
      if (next === undefined) break;
      this.time = next.at;
      this.timers = this.timers.filter((one) => one !== next);
      next.call();
    }
    this.time = until;
    await settle();
  }

  /** The requests of a kind, as `METHOD /path`. */
  sent(what: string): readonly Request[] {
    return this.requests.filter((request) => `${request.method} ${request.path}` === what);
  }
}

/** Lets every promise that is ready go on. */
export async function settle(): Promise<void> {
  for (let turn = 0; turn < 20; turn += 1) await Promise.resolve();
}
