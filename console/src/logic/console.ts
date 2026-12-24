/**
 * The console: who is signed in, which page is open, and what follows an order. It draws nothing
 * and knows no screen (ARC-3.1): the screens read its cells and hand it the commands of their buttons.
 */

import type { Session } from "../../generated/interface";
import { Client, RETRY, type AnswerOf, type Details, type OrderOutcome, type ReadName } from "../client/client";
import { Feed, REFRESH, type Ending, type Rhythm } from "../client/feed";
import type { Surroundings } from "../client/surroundings";
import { Watch } from "../client/watch";
import { Cell } from "./cell";
import type { Command } from "./command";
import { questionOf, type Question } from "./dialogs";
import { pageOf, Pages, PATHS, taskPath, type Page } from "./pages";
import { orderProblem, recordChanged, type ProblemView } from "./problem";
import { chooseLanguage, Texts } from "./texts";

/** Who uses the console. */
export type Entrance =
  | { readonly status: "loading" }
  | { readonly status: "failed" }
  | { readonly status: "in"; readonly session: Session }
  | { readonly status: "refused"; readonly session: Session }
  /** The order to sign out has no answer yet: the page is covered at once. */
  | { readonly status: "leaving" }
  | { readonly status: "out"; readonly reason: "unused" | "ended" | "absent" | "left" };

/** Whether the whole section is of this person, and not only the record (ADM-1.1). */
export const administers = (entrance: Entrance): boolean =>
  entrance.status === "in" && entrance.session.roles.includes("administrator");

/** A short word below the page, with a way to undo it when there is one. */
export interface Toast {
  readonly text: string;
  readonly undo: (() => void) | null;
}

/** What the console asks of the browser around it. */
export interface Place {
  /** Shows another address of the console. */
  readonly go: (path: string) => void;
  /** Puts another address in the place of this one, without a step back to it. */
  readonly rename: (path: string) => void;
  /** Leaves the console for an address of `ornis` that is not one of its pages. */
  readonly leave: (path: string) => void;
}

/** The milliseconds that a word below the page stays when nothing can be undone. */
const TOAST = 6_000;
const SIGN_IN = "/sign-in";
const SIGN_OUT = "/sign-out";
const CONFIRMATION = "/confirmation";
const ORDER_REFUSED = "ORN_ADM_ORDER_REFUSED";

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
  /** Whether the language chosen is on its way, and whether the connection was lost meanwhile. */
  readonly speaking = new Cell<"no" | "sent" | "lost">("no");
  /** Changes when an order may have changed what the page shows. */
  readonly changed = new Cell(0);

  /** The pages that this version has (ADM-2.5). */
  readonly pages: Pages;

  private readonly client: Client;
  private forgetToast: () => void = () => undefined;
  private rechecking = false;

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

  /** Reads who is signed in. When that gives nothing, the page says so and tries again by itself. */
  async enter(): Promise<void> {
    this.entrance.set({ status: "loading" });
    await this.identify();
  }

  private async identify(): Promise<void> {
    const outcome = await this.client.read("getSession");
    if (outcome.kind === "answer") {
      this.texts.set(new Texts(outcome.value.language));
      this.admit(outcome.value);
    } else if (outcome.kind === "signed-out") {
      this.entrance.set({ status: "out", reason: outcome.reason });
    } else {
      this.entrance.set({ status: "failed" });
      this.surroundings.after(RETRY, () => {
        if (this.entrance.get().status === "failed") void this.identify();
      });
    }
  }

  /** Lets a person in, to the whole section or only to the record; or says that neither is theirs (ADM-1.1). */
  private admit(session: Session): void {
    this.client.useToken(session.token);
    const reads = session.roles.includes("auditor");
    if (!session.roles.includes("administrator") && reads && this.page.get().name !== "record") {
      this.page.set({ name: "record" });
      this.place.rename(PATHS.record);
    }
    this.entrance.set({ status: session.roles.includes("administrator") || reads ? "in" : "refused", session });
  }

  /** Opens the page of an address. */
  open(path: string): void {
    this.trouble.set(null);
    this.question.set(null);
    this.page.set(pageOf(path));
    const entrance = this.entrance.get();
    if (entrance.status === "in" || entrance.status === "refused") this.admit(entrance.session);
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
    const outcome = await this.give(command, (lost) => this.sending.set({ command, lost }));
    this.sending.set(null);
    this.follow(command, outcome);
  }

  /** Closes the question without doing anything. */
  dismiss(): void {
    if (this.sending.get() === null) this.question.set(null);
  }

  /** Chooses the language of the person, here and in the modules (EXP-4.4); false when it was not kept. */
  async speak(language: string): Promise<boolean> {
    if (this.speaking.get() !== "no") return true;
    this.trouble.set(null);
    const before = this.texts.get();
    this.texts.set(new Texts(language));
    this.speaking.set("sent");
    const outcome = await this.client.order("setLanguage", { body: { language } }, (lost) => this.speaking.set(lost ? "lost" : "sent"));
    this.speaking.set("no");
    if (outcome.kind === "done") return true;
    this.texts.set(before);
    this.explain(outcome, null);
    return false;
  }

  /**
   * Ends the session of the console, and then that of the provider (ADM-2.6). The page is covered at
   * once. While `ornis` did not close the session, another order is given: none was carried out.
   */
  async signOut(): Promise<void> {
    this.entrance.set({ status: "leaving" });
    for (;;) {
      const outcome = await this.client.order("signOut");
      if (outcome.kind === "done" || outcome.kind === "signed-out") break;
      await new Promise<void>((resolve) => this.surroundings.after(RETRY, resolve));
    }
    this.client.useToken("");
    this.entrance.set({ status: "out", reason: "left" });
    this.place.leave(SIGN_OUT);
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

  private end(failure: Ending): void {
    if (failure.kind === "signed-out") this.entrance.set({ status: "out", reason: failure.reason });
    else if (failure.kind === "absent") this.page.set({ name: "absent" });
    else void this.recheck();
  }

  /**
   * A page was refused: the session is read once, to know the role that the person has now, and then
   * the page says so. It never opens the refused page again by itself (ADM-1.1).
   */
  private async recheck(): Promise<void> {
    const entrance = this.entrance.get();
    if (this.rechecking || entrance.status !== "in") return;
    this.rechecking = true;
    const outcome = await this.client.read("getSession", { background: true });
    this.rechecking = false;
    if (outcome.kind === "signed-out") {
      this.end(outcome);
      return;
    }
    const session = outcome.kind === "answer" ? outcome.value : entrance.session;
    const lowered = !session.roles.includes("administrator") && session.roles.includes("auditor");
    if (lowered && this.page.get().name !== "record") this.admit(session);
    else this.entrance.set({ status: "refused", session });
  }

  private give(command: Command, lost: (isLost: boolean) => void): Promise<OrderOutcome> {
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
        return this.client.order("reviewRecord", { body: { head: command.head } }, lost);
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
    if (outcome.kind === "task") this.place.go(taskPath(outcome.task));
    else if (outcome.kind === "done") this.finish(command);
    else if (command.do === "review-record" && outcome.kind === "problem" && outcome.problem?.code === ORDER_REFUSED) {
      this.changed.set(this.changed.get() + 1);
      this.trouble.set(recordChanged(outcome.problem, this.texts.get()));
    } else this.explain(outcome, command);
  }

  /** Says why an order did nothing, or ends the page when the session or the role is no more. */
  private explain(outcome: OrderOutcome, repeat: Command | null): void {
    if (outcome.kind === "signed-out" || outcome.kind === "not-allowed") this.end(outcome);
    else this.trouble.set(orderProblem(outcome, repeat, this.texts.get()));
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
      this.explain(outcome, null);
      return;
    }
    this.changed.set(this.changed.get() + 1);
    this.tell(this.texts.get().say("app.undone"));
  }
}
