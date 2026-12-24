<script lang="ts">
  import type { IconName } from "../../generated/icons";
  import type { Weight } from "../logic/command";
  import Icon from "./Icon.svelte";
  import Tick from "./Tick.svelte";

  /** A button that acts on the page itself, with the word that says it is done. */
  interface Props {
    label: string;
    onpress: () => void;
    weight?: Weight;
    icon?: IconName;
    /** The word once it is done; empty while it is not. */
    done?: string;
    busy?: boolean;
    first?: boolean;
  }
  const { label, onpress, weight = "plain", icon, done = "", busy = false, first = false }: Props = $props();
  let button = $state<HTMLButtonElement>();

  $effect(() => {
    if (first) button?.focus();
  });
</script>

<button bind:this={button} type="button" class="button {weight}" aria-disabled={busy} aria-busy={busy} onclick={() => { if (!busy) onpress(); }}>
  {#if done !== ""}
    <Tick /><span class="words">{done}</span>
  {:else}
    {#if busy}<Icon name="loader-circle" spins />{:else if icon}<Icon name={icon} />{/if}
    <span class="words">{label}</span>
  {/if}
</button>
<span class="hidden" role="status">{done}</span>
