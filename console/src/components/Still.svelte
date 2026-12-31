<script lang="ts">
  import Logo from "./Logo.svelte";
  import { onMount, tick, type Snippet } from "svelte";
  import { around } from "../page/context";
  import { focusTitle } from "../page/router";

  /** A page without a bar: who reads it cannot use the console now. */
  interface Props {
    title: string;
    children: Snippet;
  }
  const { title, children }: Props = $props();
  const { texts } = around().console;
  // It takes the place of any other page by itself: its title is said aloud, once the page before
  // it is gone with its dialog, which would keep the focus.
  onMount(() => void tick().then(focusTitle));
</script>

<svelte:head><title>{$texts.say("app.of-installation", { page: title })}</title></svelte:head>
<main class="still">
  <div class="stack-24">
    <p class="brand" translate="no"><Logo size="large" />Ornis</p>
    <h1 tabindex="-1">{title}</h1>
    {@render children()}
  </div>
</main>
