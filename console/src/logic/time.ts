/**
 * Times as a person reads them (PRC-4.3). The digits are those that the installation sent, in its
 * own zone: the browser converts nothing. An age is counted from the clock of the installation.
 */

import type { Clock, Moment } from "../../generated/interface";
import { whole } from "./shown";
import type { Texts } from "./texts";

const SECOND = 1000;
const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** The present of the installation: its clock at an answer, and the seconds since then. */
export interface Present {
  readonly clock: Clock;
  readonly elapsed: number;
}

const instant = (moment: Moment): number => Date.parse(moment) / SECOND;

/** The seconds from a moment to the present, never negative. */
export function age(moment: Moment, present: Present): number {
  return Math.max(0, instant(present.clock.now) + present.elapsed - instant(moment));
}

/** `2026-12-23`. */
export const dayOf = (moment: Moment): string => whole(moment.slice(0, 10));

/** `02:30`. */
export const hourOf = (moment: Moment): string => moment.slice(11, 16);

/** `2026-12-23 02:30`, where the zone is already told. */
export const plainMoment = (moment: Moment): string => `${dayOf(moment)} ${hourOf(moment)}`;

/** `2026-12-23 02:30 (America/La_Paz)`. */
export function fullMoment(moment: Moment, zone: string, texts: Texts): string {
  return texts.say("app.moment", { moment: plainMoment(moment), zone });
}

/** `10:42 (America/La_Paz)`, or the whole moment when it is not of today. */
export function hourWithZone(moment: Moment, present: Present, texts: Texts): string {
  const today = dayOf(moment) === dayAt(present, 0);
  return texts.say("app.moment", { moment: today ? hourOf(moment) : plainMoment(moment), zone: present.clock.zone });
}

/** The present of the installation as a moment, to the second. */
export function momentOf(present: Present): Moment {
  const now = present.clock.now;
  const local = new Date(Date.parse(`${now.slice(0, 19)}Z`) + present.elapsed * SECOND);
  return local.toISOString().slice(0, 19) + now.slice(19);
}

/** The local date some days after that of the present. */
function dayAt(present: Present, days: number): string {
  const date = new Date(`${momentOf(present).slice(0, 10)}T00:00:00Z`);
  date.setUTCDate(date.getUTCDate() + days);
  return dayOf(date.toISOString());
}

/** An age inside a sentence, "12 seconds ago", for what is checked again and again. */
export function ago(moment: Moment, present: Present, texts: Texts): string {
  const seconds = Math.floor(age(moment, present));
  if (seconds < 3) return texts.say("ago.now");
  if (seconds < MINUTE) return texts.say("ago.seconds", { count: seconds });
  if (seconds < DAY) return texts.say("ago.minutes", { count: Math.floor(seconds / MINUTE) });
  return fullMoment(moment, present.clock.zone, texts);
}

/** An age on its own, "8 hours ago". */
export function since(moment: Moment, present: Present, texts: Texts): string {
  const seconds = age(moment, present);
  if (seconds < MINUTE) return texts.say("since.now");
  if (seconds < HOUR) return texts.say("since.minutes", { count: Math.floor(seconds / MINUTE) });
  if (seconds < DAY) return texts.say("since.hours", { count: Math.floor(seconds / HOUR) });
  return texts.say("since.days", { count: Math.floor(seconds / DAY) });
}

/** A moment to come: "Tomorrow, 02:30". */
export function upcoming(moment: Moment, present: Present, texts: Texts): string {
  const time = hourOf(moment);
  if (dayOf(moment) === dayAt(present, 0)) return texts.say("day.today", { time });
  if (dayOf(moment) === dayAt(present, 1)) return texts.say("day.tomorrow", { time });
  return plainMoment(moment);
}

/** Whether a moment comes in the night after the present: before noon of the next day. */
export function isTonight(moment: Moment, present: Present): boolean {
  const seconds = instant(moment) - instant(present.clock.now) - present.elapsed;
  return seconds >= 0 && seconds < DAY && hourOf(moment) < "12:00";
}
