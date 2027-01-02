/** Starts the console in the page. */

import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";
import "../generated/tokens.css";
import "./styles/base.css";
import "./styles/controls.css";
import "./styles/parts.css";
import "./styles/forms.css";
import "./styles/sheets.css";
import "./styles/pages.css";
import "./styles/themes.css";
import { mount } from "svelte";
import { BROWSER } from "./client/browser";
import { AVAILABLE } from "./logic/available";
import { Console } from "./logic/console";
import { followTheme } from "./page/appearance";
import { Router } from "./page/router";
import App from "./App.svelte";

const target = document.getElementById("console");
if (target !== null) {
  followTheme();
  const router = new Router();
  const console = new Console(BROWSER, router, location.pathname, navigator.languages, AVAILABLE);
  router.serve(console);
  // What the server wrote for whoever waited until now.
  target.replaceChildren();
  mount(App, { target, props: { console } });
  void console.enter();
}
