<script lang="ts">
  import { waitingView } from "../logic/placeholder";
  import { around } from "../page/context";
  import HomeBody from "./HomeBody.svelte";

  /** The exact shape of the first screen while it loads. A screen reader hears only that it loads. */
  const { console } = around();
  const { texts } = console;
</script>

<main class="hidden">
  <h1 tabindex="-1">{$texts.say("home.title")}</h1>
  <p role="status">{$texts.say("app.loading")}</p>
</main>
<div class="waiting" aria-hidden="true" inert><HomeBody view={waitingView(console.pages, $texts)} empty /></div>
