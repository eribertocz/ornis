/** Goes from one page of the console to another without loading it again, and back. */

import { tick } from "svelte";
import type { Console, Place } from "../logic/console";

const CALM = "(prefers-reduced-motion: reduce)";

/** The addresses of the console in the browser. */
export class Router implements Place {
  private console: Console | null = null;

  /** Serves a console: the back button, and a page that the browser kept while it was away. */
  serve(console: Console): void {
    this.console = console;
    addEventListener("popstate", (event) => this.show(!event.hasUAVisualTransition));
    addEventListener("pageshow", (event) => {
      if (event.persisted) location.reload();
    });
    document.addEventListener("click", (event) => this.follow(event));
    document.addEventListener("focusin", showWhole);
  }

  readonly go = (path: string): void => {
    if (path !== location.pathname) history.pushState(null, "", path);
    this.show(true, true);
  };

  readonly leave = (path: string): void => {
    location.assign(path);
  };

  /** Follows a link of the console; any other link, or a new tab, is left to the browser. */
  private follow(event: MouseEvent): void {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const link = event.target instanceof Element ? event.target.closest("a") : null;
    if (link === null || link.target !== "" || link.hasAttribute("download") || link.origin !== location.origin) return;
    if (link.hash !== "") return;
    event.preventDefault();
    this.go(link.pathname);
  }

  private show(moving: boolean, forward = false): void {
    const change = async (): Promise<void> => {
      this.console?.open(location.pathname);
      await tick();
      if (forward) scrollTo(0, 0);
      focusTitle();
    };
    // The tests of the browser and some persons ask for no motion: the page changes at once.
    if (!moving || matchMedia(CALM).matches || !("startViewTransition" in document)) void change();
    else document.startViewTransition(change);
  }
}

/** Brings what the keyboard reached wholly in sight: some browsers leave it cut by the edge. */
function showWhole(event: FocusEvent): void {
  const { target } = event;
  if (target instanceof HTMLElement && target.tagName !== "H1" && target.matches(":focus-visible")) target.scrollIntoView({ block: "nearest" });
}

/** The title of a page receives the focus, so that a screen reader says where the person is. */
export function focusTitle(): void {
  document.querySelector<HTMLElement>("h1")?.focus({ preventScroll: true });
}

