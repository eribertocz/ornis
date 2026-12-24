/** The theme of the tokens that the settings of the device ask for (EXP-5.1). */

/** What the device prefers. */
export interface Preferences {
  readonly dark: boolean;
  readonly moreContrast: boolean;
  readonly printing: boolean;
}

/** The name of a theme of the tokens. */
export type Theme = "light" | "dark" | "high-contrast-light" | "high-contrast-dark";

/** The theme for the preferences. Paper is always light. */
export function themeOf({ dark, moreContrast, printing }: Preferences): Theme {
  const tone = dark && !printing ? "dark" : "light";
  return moreContrast ? `high-contrast-${tone}` : tone;
}
