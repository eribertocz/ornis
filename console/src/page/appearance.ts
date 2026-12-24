/** Follows the settings of the device: the theme (EXP-5.1), and paper when printing. */

import { themeOf } from "../logic/theme";

const DARK = "(prefers-color-scheme: dark)";
const MORE_CONTRAST = "(prefers-contrast: more)";
const PRINT = "print";

/** Keeps the theme of the page as the device asks. */
export function followTheme(): void {
  const queries = [DARK, MORE_CONTRAST, PRINT].map((query) => matchMedia(query));
  const apply = (): void => {
    const [dark = false, moreContrast = false, printing = false] = queries.map((query) => query.matches);
    document.documentElement.dataset["theme"] = themeOf({ dark, moreContrast, printing });
  };
  for (const query of queries) query.addEventListener("change", apply);
  apply();
}
