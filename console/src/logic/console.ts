/**
 * The console: who is signed in, which page is open, and what follows an order. It draws nothing
 * and knows no screen (ARC-3.1): the screens read its cells and hand it the commands of their buttons.
 */

import type { Confirmed, Invitation, NewRecoveryKey, Session } from "../../generated/interface";
import { Client, RETRY, type AnswerOf, type Details, type OrderOutcome, type ReadName } from "../client/client";
import { Feed, REFRESH, type Ending, type Rhythm } from "../client/feed";
import type { Surroundings } from "../client/surroundings";
import { Watch } from "../client/watch";
import { Cell } from "./cell";
import type { Command, Give } from "./command";
import { questionOf, type Question } from "./dialogs";
import { doneWord, orderOf } from "./orders";
import { invitationPath, pageOf, Pages, PATHS, taskPath, type Page } from "./pages";
import { noteView, orderProblem, problemView, recordChanged, type ProblemView } from "./problem";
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

/**
 * What `ornis` gives once and keeps nowhere: a one-time link and a new recovery key. It is only here,
 * in the memory of the page, and goes when another page opens (ACS-6.2, BKP-2.2).
 */
export interface Handed {
  readonly link: Invitation | null;
  readonly key: NewRecoveryKey | null;
}

/** What the console asks of the browser around it. */
export interface Place {
  /** Shows another address of the console. */
  readonly go: (path: string) => void;
  /** Puts another address in the place of this one, without a step back to it. */
  readonly rename: (path: string) => void;
  /** Leaves the console for an address of `ornis` that is not one of its pages. */
  readonly leave: (path: string) => void;
  /** Opens an address of `ornis` beside this page; false when the browser refuses. */
  readonly beside: (path: string) => boolean;
}

/** The milliseconds that a word below the page stays when nothing can be undone. */
const TOAST = 6_000;
const SIGN_IN = "/sign-in";
const SIGN_OUT = "/sign-out";
const CONFIRMATION = "/confirmation";
const NOTHING: Handed = { link: null, key: null };
/** The pages of what is handed. */
const KEEPS: readonly Page["name"][] = ["invitation", "recoveryKey"];
/** The orders that give a link. */
const LINKS: readonly string[] = ["invitePerson", "inviteAgain", "giveRegistrationLink"];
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
  /** What was given once, for the page that shows it. */
  readonly handed = new Cell<Handed>(NOTHING);
  /** Whether the page of the provider for another passkey was opened beside this one (IDP-4.11). */
  readonly registering = new Cell(false);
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
      this.client.useToken(outcome.value.token);
      if (outcome.value.confirmed) await this.takeConfirmed();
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

  /** The answer of the order that a fresh sign-in confirmed (ADM-1.8), before its page is drawn. */
  private async takeConfirmed(): Promise<void> {
    const outcome = await this.client.order("takeConfirmed");
    if (outcome.kind !== "done" || outcome.given === undefined) return;
    const confirmed: Confirmed = outcome.given;
    const texts = this.texts.get();
    this.handed.set({ link: confirmed.link, key: confirmed.recovery_key });
    if (confirmed.problem !== null) this.trouble.set(problemView(confirmed.problem, null, texts));
    if (confirmed.state === "refused") return;
    const [note] = confirmed.notes;
    if (note !== undefined) this.trouble.set(noteView(note, texts));
    const word = doneWord(confirmed, texts);
    if (word !== "") this.tell(word);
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
    const page = pageOf(path);
    // Its own link, pressed again, is the way back to its beginning.
    if (!KEEPS.includes(page.name) || page.name === this.page.get().name) this.handed.set(NOTHING);
    this.registering.set(false);
    this.page.set(page);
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

  /** Gives an order whose outcome the page itself says. */
  carry(command: Give): Promise<OrderOutcome> {
    return this.give(command, () => undefined);
  }

  /** Opens an address of `ornis` beside this page, or in its place when the browser refuses. */
  openBeside(path: string): void {
    if (!this.place.beside(path)) this.place.leave(path);
  }

  /** Opens another page. */
  show(path: string): void {
    this.place.go(path);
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
    this.handed.set(NOTHING);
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
    if (failure.kind === "signed-out") this.handed.set(NOTHING);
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
    const order = orderOf(command);
    if (order === null) return Promise.resolve({ kind: "done" });
    return this.client.order(order.name, order.details, lost);
  }

  private follow(command: Command, outcome: OrderOutcome): void {
    if (outcome.kind === "confirm" && command.do === "give" && command.order === "addPasskey" && this.place.beside(CONFIRMATION)) {
      this.registering.set(true);
      return;
    }
    if (outcome.kind === "confirm") {
      // The question stays, with its button waiting, until the browser leaves for the sign-in.
      this.sending.set({ command, lost: false });
      this.place.leave(CONFIRMATION);
      return;
    }
    this.question.set(null);
    if (outcome.kind === "task") this.place.go(taskPath(outcome.task));
    else if (outcome.kind === "done") this.finish(command, outcome.given);
    else if (command.do === "review-record" && outcome.kind === "problem" && outcome.problem?.code === ORDER_REFUSED) {
      this.changed.set(this.changed.get() + 1);
      this.trouble.set(recordChanged(outcome.problem, this.texts.get()));
    } else this.explain(outcome, command);
  }

  /** Says why an order did nothing, or ends the page when the session or the role is no more. */
  explain(outcome: OrderOutcome, repeat: Command | null): void {
    if (outcome.kind === "signed-out" || outcome.kind === "not-allowed") this.end(outcome);
    else this.trouble.set(orderProblem(outcome, repeat, this.texts.get()));
  }

  /** What follows an order that is done; `given`, what it answered once. */
  private finish(command: Command, given: unknown): void {
    this.changed.set(this.changed.get() + 1);
    if (command.do === "give") {
      this.finishGiven(command, given);
      return;
    }
    if (command.do !== "answer-notice") return;
    if (command.answer === "reviewed") {
      this.tell(this.texts.get().say("progress.done"));
      return;
    }
    const key = command.answer === "not_wanted" ? "notices.not-wanted-done" : "progress.done";
    this.tell(this.texts.get().say(key), () => void this.reopen(command.notice));
  }

  private finishGiven({ order, after = {} }: Give, given: unknown): void {
    const { to, say, undo } = after;
    if (LINKS.includes(order)) {
      const link = (given ?? null) as Invitation | null;
      if (link === null) this.tell(this.texts.get().say("invitation.gone"));
      this.place.go(link === null ? PATHS.people : invitationPath(link.person));
      // After the page changed, which forgets what the one before had.
      this.handed.set({ link, key: null });
      return;
    }
    if (order === "makeRecoveryKey") {
      this.handed.set({ link: null, key: (given ?? null) as NewRecoveryKey | null });
      if (given === undefined) this.tell(this.texts.get().say("recovery-key.gone"));
    }
    if (to !== undefined) this.place.go(to);
    if (say !== undefined) this.tell(say, undo === undefined ? null : () => void this.revert(undo));
  }

  /** Gives the order that undoes the last one. */
  private async revert(undo: Give): Promise<void> {
    this.hush();
    await this.run(undo);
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
