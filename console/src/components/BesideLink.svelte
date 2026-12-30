<script lang="ts">
  import type { Snippet } from "svelte";
  import { around } from "../page/context";
  import Arrival from "./Arrival.svelte";
  import Icon from "./Icon.svelte";

  /**
   * The way to a page of the provider that does not come back: it opens in another tab because a person
   * pressed a link, which no browser refuses, and this page says that it waits (IDP-4.11).
   */
  interface Props {
    label: string;
    to: string;
    /** The other buttons of its line. */
    children?: Snippet;
  }
  const { label, to, children }: Props = $props();
  const { texts } = around().console;
  let waiting = $state(false);
</script>

{#if waiting}
  <div class="stack-8 half arrives">
    <Arrival here={false} words={$texts.say("passkey.waiting")} />
    <p>{$texts.say("passkey.beside")}</p>
  </div>
{/if}
<div class="buttons">
  <a class="button {waiting ? "plain" : "primary"}" href={to} target="_blank" rel="noopener" onclick={() => (waiting = true)}>
    <Icon name="external-link" /><span class="words">{label}</span>
  </a>
  {@render children?.()}
</div>
