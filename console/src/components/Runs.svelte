<script lang="ts">
  import type { Run } from "../logic/texts";

  /** A text whose catalog gives more weight to some words. */
  interface Props {
    runs: readonly Run[];
  }
  const { runs }: Props = $props();
</script>

{#each runs as run, index (index)}{#if run.strong}<b>{run.text}</b>{:else}{run.text}{/if}{/each}
