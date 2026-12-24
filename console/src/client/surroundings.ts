/**
 * What the console takes from outside itself: the network, the clock and the randomness (ENG-1.7).
 * The tests give their own.
 */

/** An answer of the server, before anything in it is trusted. */
export interface Answer {
  readonly status: number;
  /** The body read as JSON; undefined when it is empty or is not JSON. */
  readonly body: unknown;
}

/** A request to the server. */
export interface Request {
  readonly method: string;
  readonly path: string;
  readonly headers: Readonly<Record<string, string>>;
  readonly body: unknown;
  /** The longest wait, in milliseconds. */
  readonly patience: number;
}

/** What a stream of events tells. */
export interface Listener {
  /** An event with its name and its data. */
  readonly event: (name: string, data: string) => void;
  /** The stream broke. Nothing more comes from it. */
  readonly broken: () => void;
}

/** The doors of the console to what is outside. */
export interface Surroundings {
  /** Sends a request. Rejects when no answer arrives. */
  readonly send: (request: Request) => Promise<Answer>;
  /** Opens a stream of events, and gives how to close it. */
  readonly listen: (path: string, names: readonly string[], listener: Listener) => () => void;
  /** The seconds of a clock that only goes forward. */
  readonly seconds: () => number;
  /** Calls once after some milliseconds, and gives how to forget it. */
  readonly after: (milliseconds: number, call: () => void) => () => void;
  /** 128 random bits as 32 lower-case hexadecimal digits. */
  readonly identifier: () => string;
  /** Whether the person can see the page now. */
  readonly visible: () => boolean;
}
