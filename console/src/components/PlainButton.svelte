<script lang="ts">
  import type { IconName } from "../../generated/icons";
  import type { Weight } from "../logic/command";
  import Icon from "./Icon.svelte";
  import Tick from "./Tick.svelte";

  /** A button that acts on the page itself, with the word that says it is done. */
  interface Props {
    label: string;
    onpress?: () => void;
    weight?: Weight;
    icon?: IconName;
    /** The word once it is done; empty while it is not. */
    done?: string;
    busy?: boolean;
    first?: boolean;
    /** Whether it sends the form around it, so that Enter does the same. */
    submits?: boolean;
    /** Whether there is nothing to do yet. */
    idle?: boolean;
  }
  const { label, onpress = () => undefined, weight = "plain", icon, done = "", busy = false, first = false, submits = false, idle = false }: Props = $props();
  let button = $state<HTMLButtonElement>();

  $effect(() => {
    if (first) button?.focus();
  });

  function press(event: MouseEvent): void {
    if (busy || idle) event.preventDefault();
    else onpress();
  }
</script>

<button bind:this={button} type={submits ? "submit" : "button"} class="button {weight}" aria-disabled={busy || idle} aria-busy={busy} onclick={press}>
  {#if done !== ""}
    <Tick /><span class="words">{done}</span>
  {:else}
    {#if busy}<Icon name="loader-circle" spins />{:else if icon}<Icon name={icon} />{/if}
    <span class="words">{label}</span>
  {/if}
</button>
<span class="hidden" role="status">{done}</span>
