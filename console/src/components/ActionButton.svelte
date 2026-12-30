<script lang="ts">
  import type { IconName } from "../../generated/icons";
  import type { Action } from "../logic/command";
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";

  /** The button of an action: a link when it leads to a page, so that it opens in a new tab too. */
  interface Props {
    action: Action;
    icon?: IconName;
  }
  const { action, icon }: Props = $props();
  const { console } = around();
  const { sending } = console;
  const own = $derived("command" in action.target ? action.target.command : null);
  const busy = $derived(own !== null && JSON.stringify($sending?.command) === JSON.stringify(own));

  function press(): void {
    if (own !== null) void console.run(own);
  }
</script>

{#snippet face()}
  {#if busy}
    <Icon name="loader-circle" spins />
  {:else if icon}
    <Icon name={icon} />
  {/if}
  <span class="words">{busy && action.waiting ? action.waiting : action.label}</span>
{/snippet}

{#if "to" in action.target}
  <a class="button {action.weight}" href={action.target.to}>{@render face()}</a>
{:else}
  <button type="button" class="button {action.weight}" aria-disabled={$sending !== null} aria-busy={busy} onclick={press}>
    {@render face()}
  </button>
{/if}
