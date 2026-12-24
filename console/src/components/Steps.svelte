<script lang="ts">
  import type { Run } from "../logic/texts";
  import Runs from "./Runs.svelte";

  /** What to do, with numbers when there is more than one step. */
  interface Props {
    steps: readonly (readonly Run[])[];
  }
  const { steps }: Props = $props();
</script>

{#if steps.length > 1}
  <ol class="numbers">
    {#each steps as step, index (index)}<li><p><Runs runs={step} /></p></li>{/each}
  </ol>
{:else}
  {#each steps as step, index (index)}<p><Runs runs={step} /></p>{/each}
{/if}
