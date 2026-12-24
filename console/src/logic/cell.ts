/** A value that tells its readers when it changes: the contract of the stores of Svelte. */
export interface Readable<Value> {
  readonly subscribe: (reader: (value: Value) => void) => () => void;
  readonly get: () => Value;
}

/** A value that its owner changes. */
export class Cell<Value> implements Readable<Value> {
  private readonly readers = new Set<(value: Value) => void>();

  constructor(private value: Value) {}

  readonly get = (): Value => this.value;

  readonly set = (value: Value): void => {
    this.value = value;
    for (const reader of [...this.readers]) reader(value);
  };

  readonly subscribe = (reader: (value: Value) => void): (() => void) => {
    this.readers.add(reader);
    reader(this.value);
    return () => this.readers.delete(reader);
  };
}
