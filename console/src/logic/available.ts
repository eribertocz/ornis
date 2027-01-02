/**
 * The pages that this version has: the one list that decides which buttons, rows and links exist
 * (ADM-2.5). The issue that draws a later page adds it here, and every way to it appears. The build
 * of the tests that compares with the sketch puts `tests/every-page.ts` in the place of this file.
 */

import { PATHS } from "./pages";

/** The addresses that have a page. */
export const AVAILABLE: readonly string[] = [
  PATHS.home,
  PATHS.services,
  PATHS.address,
  PATHS.devices,
  PATHS.guide,
  PATHS.names,
  PATHS.namesComputer,
  PATHS.namesRouter,
  PATHS.backups,
  PATHS.backupSettings,
  PATHS.checkCode,
  PATHS.seals,
  PATHS.restore,
  PATHS.record,
  PATHS.versions,
  PATHS.other,
  PATHS.report,
  PATHS.keys,
  PATHS.recoveryKey,
  PATHS.pause,
  PATHS.people,
  PATHS.invite,
  PATHS.passkey,
];
