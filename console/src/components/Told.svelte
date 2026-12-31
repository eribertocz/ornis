<script lang="ts">
  import type { Snippet } from "svelte";
  import type { IconName } from "../../generated/icons";
  import Icon from "./Icon.svelte";

  /** Something to know, that is no error: with its title and its words. */
  interface Props {
    tone: "positive" | "warning";
    title: string;
    why?: string;
    children?: Snippet;
  }
  const { tone, title, why = "", children }: Props = $props();
  const icon: IconName = $derived(tone === "positive" ? "circle-check" : "triangle-alert");
</script>

<div class="message {tone}">
  <Icon name={icon} />
  <div>
    <h2 class="as-text">{title}</h2>
    {#if why !== ""}<p>{why}</p>{/if}
    {@render children?.()}
  </div>
</div>
