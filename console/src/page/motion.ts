/**
 * The movement of a row that arrives, leaves or changes its place (EXP-7.6). Its durations are those
 * of the design tokens, it changes only the opacity and the place, and with reduced motion things
 * change at once. What a page has of its own when it opens moves with its stylesheet.
 */

import type { AnimationConfig } from "svelte/animate";
import type { TransitionConfig } from "svelte/transition";

const CALM = "(prefers-reduced-motion: reduce)";
const SECOND = 1000;
/** Enough to be nearer than a pixel. */
const HALVINGS = 12;

/** The milliseconds of a token of duration. */
function lasting(token: "touch" | "open" | "move"): number {
  if (matchMedia(CALM).matches) return 0;
  const written = getComputedStyle(document.documentElement).getPropertyValue(`--duration-${token}`).trim();
  return Number.parseFloat(written) * (written.endsWith("ms") ? 1 : SECOND);
}

/** A coordinate of the curve of Bézier whose middle points are `first` and `second`, from 0 to 1. */
const curve = (at: number, first: number, second: number): number =>
  3 * (1 - at) ** 2 * at * first + 3 * (1 - at) * at ** 2 * second + at ** 3;

/** A token of easing, as a function of the time that passed. */
function easing(token: "enter" | "exit" | "move"): (part: number) => number {
  const written = getComputedStyle(document.documentElement).getPropertyValue(`--easing-${token}`);
  const [x1 = 0, y1 = 0, x2 = 1, y2 = 1] = (written.match(/-?[\d.]+/g) ?? []).map(Number);
  return (part) => {
    let [low, high] = [0, 1];
    for (let turn = 0; turn < HALVINGS; turn += 1) {
      const middle = (low + high) / 2;
      if (curve(middle, x1, x2) < part) low = middle;
      else high = middle;
    }
    return curve((low + high) / 2, y1, y2);
  };
}

/** A row that arrives or leaves: only its opacity, because the others take its place. */
export const fades = (_: Element, { arrives = false } = {}): TransitionConfig => ({
  duration: lasting(arrives ? "open" : "touch"),
  easing: easing(arrives ? "enter" : "exit"),
  css: (part) => `opacity:${part}`,
});

/** A row that goes from where it was to where it is. */
export function settles(_: Element, { from, to }: { from: DOMRect; to: DOMRect }): AnimationConfig {
  const [x, y] = [from.left - to.left, from.top - to.top];
  if (x === 0 && y === 0) return { duration: 0 };
  return { duration: lasting("move"), easing: easing("move"), css: (_part, left) => `translate:${x * left}px ${y * left}px` };
}
