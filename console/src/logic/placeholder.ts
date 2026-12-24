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
};

/** Its words are covered, and no screen reader says them. */
export const waitingView = (pages: Pages, texts: Texts): HomeView => homeView(EMPTY, { clock: EMPTY.clock, elapsed: 0 }, pages, texts);
