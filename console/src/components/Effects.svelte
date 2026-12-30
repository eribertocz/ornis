<script lang="ts">
  import type { Effect } from "../logic/keys";
  import Icon from "./Icon.svelte";

  /** What will happen, before the person decides. */
  interface Props {
    effects: readonly Effect[];
  }
  const { effects }: Props = $props();
</script>

<ul class="checks">
  {#each effects as effect, index (index)}
    <li class="check">
      <span class="muted"><Icon name={effect.icon} /></span>
      <div class="words-of"><p class="strong">{effect.title}</p>{#if effect.hint !== ""}<p class="small muted">{effect.hint}</p>{/if}</div>
    </li>
  {/each}
</ul>
