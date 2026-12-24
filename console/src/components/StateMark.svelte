<script lang="ts">
  import type { Mark } from "../logic/services";
  import Icon from "./Icon.svelte";
  import Tick from "./Tick.svelte";

  /** The icon of a state. The word beside it is said by who draws it: a color never speaks alone. */
  interface Props {
    mark: Mark;
  }
  const { mark }: Props = $props();
</script>

<span class="mark" data-state={mark} aria-hidden="true">
  {#if mark === "running"}
    <Icon name="loader-circle" spins />
  {:else if mark === "ok"}
    <Tick />
  {:else if mark === "attention"}
    <Icon name="triangle-alert" size="small" />
  {:else if mark === "bad"}
    <Icon name="x" size="small" />
  {/if}
</span>
