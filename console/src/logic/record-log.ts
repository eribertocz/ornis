/**
 * The entries of the record that the page holds (ADM-6). The first page is read again while it is
 * open, and new entries push others out of it: everything read is kept, and what is shown never
 * jumps over an entry, because the page says whether the record is complete.
 */

import type { RecordEntry, RecordPage } from "../../generated/interface";
import { Cell, type Readable } from "./cell";

/** What the page shows. */
export interface LogState {
  /** The newest first, without a gap. */
  readonly entries: readonly RecordEntry[];
  /** Whether there are older ones. */
  readonly more: boolean;
  readonly busy: boolean;
  /** Whether the last read of older ones gave nothing. */
  readonly failed: boolean;
}

/** The most reads that close a gap by themselves; the button goes on from there. */
const READS = 20;

/** The entries read, each with the one that `ornis` said that comes before it. */
export class RecordLog {
  private readonly cell = new Cell<LogState>({ entries: [], more: false, busy: false, failed: false });
  private readonly known = new Map<number, RecordEntry>();
  /** The number of the entry before each one; null for the first of the record. */
  private readonly older = new Map<number, number | null>();
  private newest: number | null = null;
  private last: RecordPage | null = null;

  /** `before` reads the entries before a number; null when it gave nothing. */
  constructor(private readonly before: (entry: number) => Promise<RecordPage | null>) {}

  /** What the page shows now. */
  get state(): Readable<LogState> {
    return this.cell;
  }

  /** Takes the newest page. When it does not meet what was known, the entries between are read. */
  learn(page: RecordPage): void {
    if (page === this.last) return;
    this.last = page;
    this.newest = this.keep(page, Number.POSITIVE_INFINITY);
    this.show();
    if (this.hasGap()) void this.read(READS);
  }

  /** Reads the entries before the last one shown. */
  loadMore(): Promise<void> {
    return this.read(1);
  }

  /** Keeps a page and gives its first number. What was read last wins: an entry may be altered. */
  private keep(page: RecordPage, limit: number): number | null {
    let first: number | null = null;
    let above: number | null = null;
    for (const entry of page.entries) {
      // Always downwards, whatever an answer says: the way through the entries has an end.
      if (entry.entry >= (above ?? limit)) continue;
      this.known.set(entry.entry, entry);
      if (above !== null) this.older.set(above, entry.entry);
      first ??= entry.entry;
      above = entry.entry;
    }
    if (above !== null && !page.more) this.older.set(above, null);
    return first;
  }

  /** The entries from the newest down to the first whose older one is not known. */
  private run(): readonly RecordEntry[] {
    const run: RecordEntry[] = [];
    let number = this.newest;
    while (number !== null) {
      const entry = this.known.get(number);
      if (entry === undefined) break;
      run.push(entry);
      number = this.older.get(number) ?? null;
    }
    return run;
  }

  /** Whether an entry already read is not shown, because those above it are missing. */
  private hasGap(): boolean {
    const last = this.run().at(-1)?.entry;
    if (last === undefined || this.older.has(last)) return false;
    return [...this.known.keys()].some((entry) => entry < last);
  }

  private show(over: Partial<LogState> = {}): void {
    const entries = this.run();
    const last = entries.at(-1)?.entry;
    this.cell.set({ ...this.cell.get(), entries, more: last !== undefined && !this.older.has(last), ...over });
  }

  private async read(most: number): Promise<void> {
    if (this.cell.get().busy) return;
    this.show({ busy: true, failed: false });
    let failed = false;
    for (let reads = 0; reads < most; reads += 1) {
      const last = this.run().at(-1)?.entry;
      if (last === undefined || this.older.has(last)) break;
      const page = await this.before(last);
      failed = page === null;
      if (page === null) break;
      this.older.set(last, this.keep(page, last));
      this.show();
      if (!this.hasGap()) break;
    }
    this.show({ busy: false, failed });
  }
}
