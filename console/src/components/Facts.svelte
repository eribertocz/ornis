<script lang="ts">
  import type { Fact } from "../logic/address";

  /** Names and their values, one under the other. */
  interface Props {
    facts: readonly Fact[];
  }
  const { facts }: Props = $props();
</script>

<dl class="facts">
  {#each facts as fact, index (index)}
    <div><dt>{fact.name}</dt><dd class={fact.tone}>{fact.value}</dd></div>
  {/each}
</dl>
