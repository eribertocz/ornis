/** What every component reaches: the console, and the second that passes. */

import { getContext, setContext } from "svelte";
import { Cell, type Readable } from "../logic/cell";
import type { Console } from "../logic/console";

const KEY = Symbol("console");
const SECOND = 1000;

interface Around {
  readonly console: Console;
  readonly now: Readable<number>;
}

/** Gives the console to every component below, with a clock that moves while the page is seen. */
export function provide(console: Console): () => void {
  const now = new Cell(console.seconds());
  setContext<Around>(KEY, { console, now });
  const timer = setInterval(() => {
    if (document.visibilityState === "visible") now.set(console.seconds());
  }, SECOND);
  return () => clearInterval(timer);
}

/** The console and its clock. */
export const around = (): Around => getContext<Around>(KEY);
