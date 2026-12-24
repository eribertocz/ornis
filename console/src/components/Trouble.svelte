<script lang="ts">
  import { around } from "../page/context";
  import LostMessage from "./LostMessage.svelte";
  import ProblemMessage from "./ProblemMessage.svelte";

  /** Why the last order did nothing, or that its answer has not arrived yet. */
  const { console } = around();
  const { trouble, sending } = console;
  let box = $state<HTMLElement>();

  $effect(() => {
    if ($trouble !== null) box?.scrollIntoView({ block: "nearest" });
  });
</script>

{#if $sending?.lost}
  <LostMessage />
{:else if $trouble !== null}
  <div class="trouble" bind:this={box}><ProblemMessage problem={$trouble} /></div>
{/if}
