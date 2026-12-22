// The results of the job (PRT-5.1): one row per candidate, platform and item, each green, yellow
// or red, with a note of one English sentence that is empty when green.

export const ITEMS = ["M1", "M2", "M3", "M4", "M5", "M7", "M8", "M9", "M10", "M11", "M12", "M13", "M15", "M16", "M17", "M19", "P4"];
export const PLATFORMS = ["linux-x86-64", "linux-arm64", "macos-x86-64", "macos-arm64", "windows-x86-64"];
export const RESULTS = ["green", "yellow", "red"];

/** One row of the results. */
export function row(candidate, platform, item, result, note = "") {
  if (!ITEMS.includes(item) || !PLATFORMS.includes(platform) || !RESULTS.includes(result)) {
    throw new Error(`invalid row ${candidate} ${platform} ${item} ${result}`);
  }
  const sentence = result === "green" ? "" : oneSentence(note);
  return { candidate, platform, item, result, note: sentence };
}

/** A note as one sentence: one line, ending with a full stop. */
function oneSentence(note) {
  const line = String(note || "It could not be tried").replace(/\s+/g, " ").trim().replace(/[.]+$/, "");
  return `${line}.`;
}

/** The rows sorted by candidate, platform and item, in byte order. */
export function sorted(rows) {
  const key = (entry) => [entry.candidate, entry.platform, entry.item];
  return [...rows].sort((left, right) => {
    const [a, b] = [key(left), key(right)];
    for (let index = 0; index < a.length; index += 1) {
      if (a[index] !== b[index]) {
        return Buffer.compare(Buffer.from(a[index]), Buffer.from(b[index]));
      }
    }
    return 0;
  });
}

/** The text of the results file: a JSON array, two-space indentation and one final newline. */
export function resultsText(rows) {
  return `${JSON.stringify(sorted(rows), null, 2)}\n`;
}

/**
 * The problem of a `start` that did not reach its ready line. Only a candidate with no program for
 * the platform, `file` undefined, may end so, at its first step (PRT-3.1): then `start` publishes
 * no name and there is none to ask for. Any other end would leave the names unchecked.
 */
export function notStartedProblem(file, started) {
  const noProgram = started.lines.some((line) => line.endsWith("publishes no program for this system."));
  if (!file && noProgram && started.lines.length === 3 && started.code === 1) {
    return [];
  }
  return [`start did not become ready, so nothing asked for the names: ${started.lines.at(-1) || "it printed nothing"}`];
}

/** The rows of a candidate that could not be tried on a platform (PRT-3.1). */
export function notTried(candidate, platform, reason) {
  return ITEMS.map((item) =>
    item === "M7" ? row(candidate, platform, item, "red", reason) : row(candidate, platform, item, "yellow", "It could not be tried")
  );
}
