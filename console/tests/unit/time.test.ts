import { expect, test } from "vitest";
import { whole } from "../../src/logic/shown";
import { ago, age, fullMoment, hourWithZone, isTonight, momentOf, since, upcoming, type Present } from "../../src/logic/time";
import { EN, ES, PRESENT } from "./support";

const later = (elapsed: number): Present => ({ ...PRESENT, elapsed });

test("adm_2_1 a moment names its zone and keeps the digits of the installation", () => {
  expect(fullMoment("2026-12-23T02:30:00-04:00", "America/La_Paz", ES)).toBe(whole("2026-12-23 02:30 (America/La_Paz)"));
  expect(fullMoment("2026-12-23T02:30:00-05:00", "UTC-05:00", EN)).toBe(whole("2026-12-23 02:30 (UTC-05:00)"));
});

test("adm_2_1 an age counts from the clock of the installation, never backwards", () => {
  expect(since("2026-12-23T02:30:00-04:00", PRESENT, ES)).toBe("Hace 8 horas");
  expect(since("2026-12-20T02:30:00-04:00", PRESENT, ES)).toBe("Hace 3 días");
  expect(since("2026-12-22T10:43:12-04:00", PRESENT, EN)).toBe("1 day ago");
  expect(since("2026-12-23T10:43:10-04:00", PRESENT, EN)).toBe("Just now");
  expect(since("2026-12-23T10:12:00-04:00", PRESENT, EN)).toBe("31 minutes ago");
  expect(age("2026-12-24T00:00:00-04:00", PRESENT)).toBe(0);
});

test("adm_2_3 the last check is told by the second, then by the minute", () => {
  const checked = "2026-12-23T10:43:00-04:00";
  expect(ago(checked, PRESENT, ES)).toBe("hace 12 segundos");
  expect(ago(checked, later(200), ES)).toBe("hace 3 minutos");
  expect(ago("2026-12-23T10:43:12-04:00", PRESENT, EN)).toBe("just now");
  expect(ago("2026-12-21T10:43:12-04:00", PRESENT, EN)).toBe(whole("2026-12-21 10:43 (America/La_Paz)"));
});

test("adm_2_1 tomorrow is the date of the installation, also as the page stays open past midnight", () => {
  const next = "2026-12-24T02:30:00-04:00";
  expect(upcoming(next, PRESENT, ES)).toBe("Mañana, 02:30");
  expect(upcoming(next, later(14 * 3600), ES)).toBe("Hoy, 02:30");
  expect(upcoming("2026-12-30T02:30:00-04:00", PRESENT, ES)).toBe(whole("2026-12-30 02:30"));
  expect(momentOf(later(48))).toBe("2026-12-23T10:44:00-04:00");
  expect(isTonight(next, PRESENT)).toBe(true);
  expect(isTonight("2026-12-23T18:00:00-04:00", PRESENT)).toBe(false);
});

test("arc_3_3 the hour alone is of today", () => {
  expect(hourWithZone("2026-12-23T10:42:00-04:00", PRESENT, EN)).toBe("10:42 (America/La_Paz)");
  expect(hourWithZone("2026-12-22T10:42:00-04:00", PRESENT, EN)).toBe(whole("2026-12-22 10:42 (America/La_Paz)"));
});
