<script lang="ts">
  import type { IconName } from "../../generated/icons";
  import type { Path } from "../logic/pages";
  import Icon from "./Icon.svelte";

  /** An entry that leads to a page, or asks a question first. */
  interface Props {
    icon: IconName;
    title: string;
    hint: string;
    to?: Path;
    onpress?: () => void;
    /** The page whose icon and title are these, so that the change of page keeps them in sight. */
    share?: string;
  }
  const { icon, title, hint, to, onpress, share }: Props = $props();
</script>

{#snippet face()}
  <span class="symbol" data-share={share && `${share}-icon`}><Icon name={icon} /></span>
  <span class="words-of">
    <span class="strong"><span data-share={share && `${share}-title`}>{title}</span></span>
    <span class="small muted">{hint}</span>
  </span>
  <span class="go"><Icon name="chevron-right" /></span>
{/snippet}

<li>
  {#if to}
    <a class="row" href={to}>{@render face()}</a>
  {:else}
    <button type="button" class="row" onclick={() => onpress?.()}>{@render face()}</button>
  {/if}
</li>
