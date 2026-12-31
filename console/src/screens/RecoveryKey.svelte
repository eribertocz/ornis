<script lang="ts">
  import KeyInUse from "../components/KeyInUse.svelte";
  import NewKey from "../components/NewKey.svelte";
  import { around } from "../page/context";

  /** Another recovery key (BKP-2.5, BKP-2.11): what allows it, and then the new one, until it is checked. */
  const { handed } = around().console;
</script>

{#if $handed.key !== null}
  <NewKey made={$handed.key} />
{:else}
  <KeyInUse />
{/if}
