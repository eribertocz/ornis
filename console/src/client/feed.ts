/**
 * What a page shows, kept fresh: read when the page opens, again every 30 seconds while the person
 * can see it (ADM-2.3), and every 5 seconds while the connection is lost. What was already known
 * stays in sight.
 */

import { Cell, type Readable } from "../logic/cell";
import { RETRY, type AnswerOf, type Client, type Details, type ReadFailure, type ReadName } from "./client";
import type { Surroundings } from "./surroundings";

/** What a page knows. */
export type Known<Value> =
  | { readonly status: "loading" }
  | { readonly status: "failed" }
  | { readonly status: "ready"; readonly value: Value; readonly at: number; readonly lost: boolean };

/** The wait between two reads, in milliseconds. */
export const REFRESH = 30_000;

/** The wait after an answer: always the same, one that the answer decides, or none, to read once. */
export type Rhythm<Value> = number | null | ((value: Value) => number);

/** The failures that end the page, and not only this read. */
export type Ending = Exclude<ReadFailure, { kind: "unreachable" | "problem" }>;

/** A read that repeats itself. */
export class Feed<Name extends ReadName> {
  private readonly cell = new Cell<Known<AnswerOf<Name>>>({ status: "loading" });
  private forget: () => void = () => undefined;
  private open = true;
  private turn = 0;

  constructor(
    private readonly client: Client,
    private readonly surroundings: Surroundings,
    private readonly name: Name,
    private readonly details: Details,
    private readonly ending: (failure: Ending) => void,
    private readonly every: Rhythm<AnswerOf<Name>> = REFRESH,
  ) {}

  /** What the page knows now. */
  get known(): Readable<Known<AnswerOf<Name>>> {
    return this.cell;
  }

  /** Reads now, because the person asked or did something; `background` when the page does by itself. */
  async refresh(background = false): Promise<void> {
    this.forget();
    this.turn += 1;
    const turn = this.turn;
    const outcome = await this.client.read(this.name, { ...this.details, background });
    // A later read, or the end of the page, makes this answer old.
    if (!this.open || turn !== this.turn) return;
    if (outcome.kind === "answer") {
      this.cell.set({ status: "ready", value: outcome.value, at: this.surroundings.seconds(), lost: false });
      const wait = typeof this.every === "function" ? this.every(outcome.value) : this.every;
      if (wait !== null) this.again(wait);
      return;
    }
    if (outcome.kind !== "unreachable" && outcome.kind !== "problem") {
      this.ending(outcome);
      return;
    }
    const known = this.cell.get();
    this.cell.set(known.status === "ready" ? { ...known, lost: true } : { status: "failed" });
    this.again(RETRY);
  }

  /** Reads again from the start, with the page as if it had just opened. */
  retry(): Promise<void> {
    this.cell.set({ status: "loading" });
    return this.refresh();
  }

  /** Forgets everything: the page closed. */
  close(): void {
    this.open = false;
    this.forget();
  }

  private again(wait: number): void {
    this.forget = this.surroundings.after(wait, () => {
      if (this.surroundings.visible()) void this.refresh(true);
      else this.again(RETRY);
    });
  }
}
