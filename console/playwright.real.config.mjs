// The tests of the real server in the three engines (ADM-1.4): the program that `ORNIS_BROWSER_CONSOLE` names, with the pages of `dist/`.
import base from "./playwright.config.mjs";

export default { ...base, testDir: "tests/real", projects: base.projects.map(({ name, use }) => ({ name, use })) };
