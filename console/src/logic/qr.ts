/** Draws a QR code from its rows, which come from `ornis`: `1` is dark. */

/** The quiet zone around the code, in modules. Four is what the standard asks. */
const MARGIN = 4;

/** The box and the path of a code. */
export interface DrawnCode {
  readonly box: string;
  readonly path: string;
}

/** One rectangle for each run of dark modules. */
export function qrPath(rows: readonly string[]): DrawnCode {
  const runs = rows.flatMap((row, y) =>
    [...row.matchAll(/1+/g)].map((run) => `M${run.index} ${y}h${run[0].length}v1h-${run[0].length}z`),
  );
  const side = rows.length + 2 * MARGIN;
  return { box: `${-MARGIN} ${-MARGIN} ${side} ${side}`, path: runs.join("") };
}
