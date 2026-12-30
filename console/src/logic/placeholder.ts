/** The first screen before its data: the same shape, so that nothing moves when the data arrives. */

import type { Installation } from "../../generated/interface";
import { homeView, type HomeView } from "./home";
import type { Pages } from "./pages";
import type { Texts } from "./texts";

const MOMENT = "2000-01-02T02:30:00+00:00";
const NAMES = ["ceyx", "accipiter", "provider", "ornis"];

const EMPTY: Installation = {
  clock: { now: "2000-01-02T10:30:00+00:00", zone: "America/Bogota" },
  checked: "2000-01-02T10:29:48+00:00",
  services: NAMES.map((service) => ({ service, name: null, state: "works", since: null, cause: null })),
  backups: { last: MOMENT, next: "2000-01-03T02:30:00+00:00", folder: { label: "Ornis", place: "E:" }, failure: null, pause: null },
  people: { active: 5, administrators: 2 },
  certificate: "current",
  version: "0.0.0",
  notices: [],
  task: null,
  paused: null,
};

/** The members that say how a part is drawn, and not a word that a person reads. */
const DRAWING = new Set(["key", "to", "state", "tone", "weight", "do"]);

/** A run of letters. The marks and the digits stay where they are, because a line may end beside them. */
const LETTERS = /\p{L}+/gu;

/**
 * The letters of each word from the last to the first: it is as wide, so its lines end in the same places,
 * and it says nothing. The stylesheet does not draw it either, in any theme.
 */
const covered = (text: string): string => text.replaceAll(LETTERS, (word) => [...word].reverse().join("")).replaceAll(/\d/g, "0");

/** The same value without a word: in no theme does it say anything. */
function blank<Value>(value: Value, member = ""): Value {
  if (typeof value === "string") return (DRAWING.has(member) ? value : covered(value)) as Value;
  if (Array.isArray(value)) return value.map((one) => blank(one)) as Value;
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).map(([name, one]) => [name, blank(one, name)])) as Value;
}

/** The shape of the first screen, which says no state because none is known (ADM-2.1). */
export function waitingView(pages: Pages, texts: Texts): HomeView {
  const view = homeView(EMPTY, false, { clock: EMPTY.clock, elapsed: 0 }, pages, texts);
  return { ...blank(view), state: "unknown" };
}
