/**
 * What the recovery sheet says (BKP-2.2, BKP-2.3): the recovery key and the check code, typed or read
 * by the camera. Both are only in the memory of the page.
 */

/** The text of the code of the sheet; the key is absent in that of a new check code (BKP-2.6). */
const SHEET = /^ORNIS1:(AGE-SECRET-KEY-PQ-1[A-Z0-9]{58})?:([0-9A-F]{64})$/;
const KEY = /^AGE-SECRET-KEY-PQ-1[A-Z0-9]{58}$/;
const CODE = /^[0-9A-F]{64}$/;
const GROUP = 4;

/** What was read of a sheet. */
export interface SheetRead {
  readonly key: string | null;
  readonly code: string;
}

/** Without what a person types between the groups, in capitals (BKP-5.1). */
const plain = (typed: string): string => typed.replaceAll(/\s/gu, "").toUpperCase();

/** Whether a whole key was typed. */
export const isKey = (typed: string): boolean => KEY.test(plain(typed));

/** Whether a whole check code was typed, with its colons or without them. */
export const isCheckCode = (typed: string): boolean => CODE.test(plain(typed).replaceAll(":", ""));

/** A key in groups of 4, as the sheet shows it. */
export const keyGroups = (key: string): string => (key.match(new RegExp(`.{1,${GROUP}}`, "g")) ?? []).join(" ");

/** A check code in pairs, as the sheet shows it. */
export const codePairs = (code: string): string => (code.match(/.{2}/g) ?? []).join(":");

/** What the code of a sheet says; null for the code of anything else, which is ignored. */
export function readSheet(text: string): SheetRead | null {
  const [, key, code] = SHEET.exec(text) ?? [];
  return code === undefined ? null : { key: key ?? null, code };
}

/** The text that the code of a sheet holds, all in the characters of the alphanumeric mode. */
export const sheetText = (key: string | null, fingerprint: string): string => `ORNIS1:${key ?? ""}:${fingerprint.replaceAll(":", "")}`;
