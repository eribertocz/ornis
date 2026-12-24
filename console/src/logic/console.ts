/**
 * The console: who is signed in, which page is open, and what follows an order. It draws nothing
 * and knows no screen (ARC-3.1): the screens read its cells and hand it the commands of their buttons.
 */

import type { Session } from "../../generated/interface";
import { Client, type AnswerOf, type Details, type OrderOutcome, type ReadName } from "../client/client";
import { Feed, REFRESH, type Ending, type Rhythm } from "../client/feed";
import type { Surroundings } from "../client/surroundings";
import { Watch } from "../client/watch";
import { Cell } from "./cell";
import type { Command } from "./command";
import { questionOf, type Question } from "./dialogs";
import { pageOf, Pages, taskPath, type Page } from "./pages";
import { orderProblem, type ProblemView } from "./problem";
import { chooseLanguage, Texts } from "./texts";

/** Who uses the console. */
export type Entrance =
  | { readonly status: "loading" }
  | { readonly status: "failed" }
  | { readonly status: "in"; readonly session: Session }
  | { readonly status: "refused"; readonly session: Session }
  | { readonly status: "out"; readonly reason: "unused" | "ended" | "absent" | "left" };

/** A short word below the page, with a way to undo it when there is one. */
export interface Toast {
  readonly text: string;
  readonly undo: (() => void) | null;
}

/** What the console asks of the browser around it. */
export interface Place {
  /** Shows another address of the console. */
  readonly go: (path: string) => void;
  /** Leaves the console for an address of `ornis` that is not one of its pages. */
  readonly leave: (path: string) => void;
}

/** The milliseconds that a word below the page stays when nothing can be undone. */
const TOAST = 6_000;
const SIGN_IN = "/sign-in";
const SIGN_OUT = "/sign-out";
const CONFIRMATION = "/confirmation";

/** The state of the console. */
export class Console {
  readonly texts: Cell<Texts>;
  readonly entrance = new Cell<Entrance>({ status: "loading" });
  readonly page: Cell<Page>;
  /** The question that is open. */
  readonly question = new Cell<Question | null>(null);
  /** Why the last order did nothing. */
  readonly trouble = new Cell<ProblemView | null>(null);
  readonly toast = new Cell<Toast | null>(null);
  /** The command that is on its way, and whether the connection was lost meanwhile. */
  readonly sending = new Cell<{ readonly command: Command; readonly lost: boolean } | null>(null);
  /** Changes when an order may have changed what the page shows. */
  readonly changed = new Cell(0);

  /** The pages that this version has (ADM-2.5). */
  readonly pages: Pages;

  private readonly client: Client;
  private forgetToast: () => void = () => undefined;

  constructor(
    private readonly surroundings: Surroundings,
    private readonly place: Place,
    path: string,
    languages: readonly string[],
    available: readonly string[],
  ) {
    this.pages = new Pages(available);
    this.client = new Client(surroundings);
    this.texts = new Cell(new Texts(chooseLanguage(languages)));
    this.page = new Cell(pageOf(path));
  }

  /** Reads who is signed in. */
  async enter(): Promise<void> {
    this.entrance.set({ status: "loading" });
    const outcome = await this.client.read("getSession");
    if (outcome.kind === "answer") {
      const session = outcome.value;
      this.client.useToken(session.token);
      this.texts.set(new Texts(session.language));
      this.entrance.set({ status: this.mayEnter(session, this.page.get()) ? "in" : "refused", session });
    } else if (outcome.kind === "signed-out") {
      this.entrance.set({ status: "out", reason: outcome.reason });
    } else {
      this.entrance.set({ status: "failed" });
    }
  }

  /** Opens the page of an address. */
  open(path: string): void {
    this.trouble.set(null);
    this.question.set(null);
    this.page.set(pageOf(path));
    const entrance = this.entrance.get();
    if (entrance.status === "in" || entrance.status === "refused") {
      const { session } = entrance;
      this.entrance.set({ status: this.mayEnter(session, this.page.get()) ? "in" : "refused", session });
    }
  }

  /** A read of a page, that repeats itself until the page closes it. */
  feed<Name extends ReadName>(name: Name, details: Details = {}, every: Rhythm<AnswerOf<Name>> = REFRESH): Feed<Name> {
    const feed = new Feed(this.client, this.surroundings, name, details, (failure) => this.end(failure), every);
    void feed.refresh();
    return feed;
  }

  /** One read that the person asked for; null when it gave nothing. */
  async readOnce<Name extends ReadName>(name: Name, details: Details): Promise<AnswerOf<Name> | null> {
    const outcome = await this.client.read(name, details);
    if (outcome.kind === "answer") return outcome.value;
    if (outcome.kind !== "unreachable" && outcome.kind !== "problem") this.end(outcome);
    return null;
  }

  /** The progress of a task, until the page closes it. */
  watch(task: string): Watch {
    const watch = new Watch(this.client, this.surroundings, task, (failure) => this.end(failure));
    void watch.start();
    return watch;
  }

  /** The seconds of the clock that only goes forward. */
  seconds(): number {
    return this.surroundings.seconds();
  }

  /** Does what a button says. */
  async run(command: Command): Promise<void> {
    if (this.sending.get() !== null) return;
    this.trouble.set(null);
    const question = questionOf(command, this.texts.get());
    if (question !== null) {
      this.question.set(question);
      return;
    }
    this.sending.set({ command, lost: false });
    const outcome = await this.give(command, () => this.sending.set({ command, lost: true }));
    this.sending.set(null);
    this.follow(command, outcome);
  }

  /** Closes the question without doing anything. */
  dismiss(): void {
    if (this.sending.get() === null) this.question.set(null);
  }

  /** Chooses the language of the person, here and in the modules (EXP-4.4). */
  async speak(language: string): Promise<void> {
    const before = this.texts.get();
    this.texts.set(new Texts(language));
    const outcome = await this.client.order("setLanguage", { body: { language } });
    if (outcome.kind !== "done") {
      this.texts.set(before);
      this.trouble.set(orderProblem(outcome, null, before));
    }
  }

  /** Ends the session of the console, and then that of the provider (ADM-2.6). */
  async signOut(): Promise<void> {
    const outcome = await this.client.order("signOut");
    if (outcome.kind === "done" || outcome.kind === "signed-out") {
      this.client.useToken("");
      this.entrance.set({ status: "out", reason: "left" });
      this.place.leave(SIGN_OUT);
    } else {
      this.trouble.set(orderProblem(outcome, null, this.texts.get()));
    }
  }

  /** Goes to sign in again. */
  signIn(): void {
    this.place.leave(SIGN_IN);
  }

  /** Shows a word below the page. */
  tell(text: string, undo: (() => void) | null = null): void {
    this.forgetToast();
    this.toast.set({ text, undo });
    if (undo === null) this.forgetToast = this.surroundings.after(TOAST, () => this.toast.set(null));
  }

  /** Closes the word below the page. */
  hush(): void {
    this.forgetToast();
    this.toast.set(null);
  }

  /** Auditors read the record, and nothing else (ADM-1.1, ADM-6.3). */
  private mayEnter(session: Session, page: Page): boolean {
    return session.roles.includes("administrator") || (page.name === "record" && session.roles.includes("auditor"));
  }

  private end(failure: Ending): void {
    if (failure.kind === "signed-out") this.entrance.set({ status: "out", reason: failure.reason });
    else if (failure.kind === "absent") this.page.set({ name: "absent" });
    else void this.enter();
  }

  private give(command: Command, lost: () => void): Promise<OrderOutcome> {
    switch (command.do) {
      case "back-up":
        return this.client.order("startBackup", {}, lost);
      case "start-service":
        return this.client.order("startService", { path: { service: command.service } }, lost);
      case "answer-notice":
        return this.client.order("answerNotice", { path: { notice: command.notice }, body: { answer: command.answer } }, lost);
      case "open-devices":
        return this.client.order("openToDevices", {}, lost);
      case "review-record":
        return this.client.order("reviewRecord", {}, lost);
      case "uninstall":
        return this.client.order("uninstall", {}, lost);
      case "ask-back-up":
      case "ask-devices":
      case "ask-review":
      case "ask-uninstall":
        return Promise.resolve({ kind: "done" });
    }
  }

  private follow(command: Command, outcome: OrderOutcome): void {
    if (outcome.kind === "confirm") {
      // The question stays, with its button waiting, until the browser leaves for the sign-in.
      this.sending.set({ command, lost: false });
      this.place.leave(CONFIRMATION);
      return;
    }
    this.question.set(null);
    if (outcome.kind === "signed-out" || outcome.kind === "not-allowed") this.end(outcome);
    else if (outcome.kind === "task") this.place.go(taskPath(outcome.task));
    else if (outcome.kind === "done") this.finish(command);
    else this.trouble.set(orderProblem(outcome, command, this.texts.get()));
  }

  private finish(command: Command): void {
    this.changed.set(this.changed.get() + 1);
    if (command.do !== "answer-notice") return;
    const key = command.answer === "not_wanted" ? "notices.not-wanted-done" : "progress.done";
    this.tell(this.texts.get().say(key), () => void this.reopen(command.notice));
  }

  private async reopen(notice: string): Promise<void> {
    this.hush();
    const outcome = await this.client.order("reopenNotice", { path: { notice } });
    if (outcome.kind !== "done") {
      this.trouble.set(orderProblem(outcome, null, this.texts.get()));
      return;
    }
    this.changed.set(this.changed.get() + 1);
    this.tell(this.texts.get().say("app.undone"));
  }
}
