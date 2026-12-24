<script lang="ts">
  import type { Snippet } from "svelte";
  import { around } from "../page/context";

  /** A page without a bar: who reads it cannot use the console now. */
  interface Props {
    title: string;
    children: Snippet;
  }
  const { title, children }: Props = $props();
  const { texts } = around().console;
</script>

<svelte:head><title>{$texts.say("app.of-installation", { page: title })}</title></svelte:head>
<main class="still">
  <div class="stack-24">
    <p class="brand" translate="no">Ornis</p>
    <h1 tabindex="-1">{title}</h1>
    {@render children()}
  </div>
</main>
