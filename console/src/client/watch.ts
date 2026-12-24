/**
 * The progress of a task (ARC-3.3): its state, then its events. When the stream breaks, or stays
 * silent for longer than `ornis` promises, the page asks again every 5 seconds and goes on alone.
 * It only reads: watching never repeats an order.
 */

import { SHAPES, type Task } from "../../generated/interface";
import { Cell, type Readable } from "../logic/cell";
import { RETRY, type Client } from "./client";
import type { Ending } from "./feed";
import { fits } from "./shape";
import type { Surroundings } from "./surroundings";

/** What the page of a task knows. */
export type Watched =
  | { readonly status: "loading" }
  | { readonly status: "failed" }
  | { readonly status: "ready"; readonly task: Task; readonly at: number; readonly lost: boolean };

/** `alive` comes at least every 10 seconds: three missing are a broken connection. */
export const SILENCE = 30_000;

/** Watches one task. */
export class Watch {
  private readonly cell = new Cell<Watched>({ status: "loading" });
  private forget: () => void = () => undefined;
  private closeStream: () => void = () => undefined;
  private open = true;
  private turn = 0;
  /** The streams in a row that broke before they said anything. */
  private mute = 0;

  constructor(
    private readonly client: Client,
    private readonly surroundings: Surroundings,
    private readonly identifier: string,
    private readonly ending: (failure: Ending) => void,
  ) {}

  /** What the page knows now. */
  get watched(): Readable<Watched> {
    return this.cell;
  }

  /** Asks for the state and then follows the events. */
  async start(background = false): Promise<void> {
    this.stop();
    this.turn += 1;
    const turn = this.turn;
    const outcome = await this.client.read("getTask", { path: { task: this.identifier }, background });
    if (!this.open || turn !== this.turn) return;
    if (outcome.kind === "answer") {
      this.learn(outcome.value);
      if (outcome.value.state === "running") this.follow();
      return;
    }
    if (outcome.kind !== "unreachable" && outcome.kind !== "problem") {
      this.ending(outcome);
      return;
    }
    const known = this.cell.get();
    this.cell.set(known.status === "ready" ? { ...known, lost: true } : { status: "failed" });
    this.forget = this.surroundings.after(RETRY, () => void this.start(true));
  }

  /** Forgets everything: the page closed. The task goes on. */
  close(): void {
    this.open = false;
    this.stop();
  }

  private stop(): void {
    this.forget();
    this.closeStream();
  }

  private learn(task: Task): void {
    this.cell.set({ status: "ready", task, at: this.surroundings.seconds(), lost: false });
  }

  private follow(): void {
    this.closeStream = this.surroundings.listen(this.client.eventsOf(this.identifier), ["task", "alive"], {
      event: (name, data) => this.hear(name, data),
      broken: () => this.broke(),
    });
    this.expect();
  }

  private hear(name: string, data: string): void {
    if (!this.open) return;
    this.mute = 0;
    this.expect();
    if (name !== "task") return;
    const task = parseTask(data);
    if (task?.task !== this.identifier) return;
    this.learn(task);
    if (task.state !== "running") this.stop();
  }

  private expect(): void {
    this.forget();
    this.forget = this.surroundings.after(SILENCE, () => this.broke());
  }

  /** Asks at once, so that a lost connection is told; but a stream that never works is not hammered. */
  private broke(): void {
    if (!this.open) return;
    this.stop();
    this.mute += 1;
    if (this.mute <= 1) void this.start(true);
    else this.forget = this.surroundings.after(RETRY, () => void this.start(true));
  }
}

function parseTask(data: string): Task | null {
  try {
    const value: unknown = JSON.parse(data);
    return fits(value, SHAPES.Task) ? (value as Task) : null;
  } catch {
    return null;
  }
}
