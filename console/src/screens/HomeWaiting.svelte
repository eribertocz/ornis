<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { waitingView } from "../logic/placeholder";
  import { around } from "../page/context";
  import { focusTitle } from "../page/router";
  import HomeBody from "./HomeBody.svelte";

  /** The exact shape of the first screen while it loads. A screen reader hears only that it loads. */
  const { console } = around();
  const { texts } = console;
  let title = $state<HTMLElement>();

  // Who came here by a link stays on the title when the real one takes its place.
  onDestroy(() => {
    if (title !== undefined && document.activeElement === title) void tick().then(focusTitle);
  });
</script>

<main class="hidden">
  <h1 tabindex="-1" bind:this={title}>{$texts.say("home.title")}</h1>
  <p role="status">{$texts.say("app.loading")}</p>
</main>
<div class="waiting" aria-hidden="true" inert><HomeBody view={waitingView(console.pages, $texts)} /></div>
