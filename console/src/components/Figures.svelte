<script lang="ts">
  import type { Figure } from "../logic/backups";

  /** The figures that matter most, each with its exact detail. */
  interface Props {
    figures: readonly Figure[];
  }
  const { figures }: Props = $props();
</script>

<dl class="figures" class:three={figures.length === 3}>
  {#each figures as figure, index (index)}
    <div>
      <dt>{figure.name}</dt>
      <dd class="value {figure.tone}">{figure.value}</dd>
      {#if figure.detail !== ""}<dd class="small muted">{figure.detail}</dd>{/if}
    </div>
  {/each}
</dl>
