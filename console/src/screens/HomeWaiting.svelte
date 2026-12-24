<script lang="ts">
  import { waitingView } from "../logic/placeholder";
  import { around } from "../page/context";
  import HomeBody from "./HomeBody.svelte";

  /** The exact shape of the first screen while it loads. */
  const { console } = around();
  const { texts } = console;
</script>

<p class="hidden" role="status">{$texts.say("app.loading")}</p>
<div class="waiting" aria-hidden="true" inert><HomeBody view={waitingView(console.pages, $texts)} /></div>
