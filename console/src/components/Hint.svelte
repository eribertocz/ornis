<script lang="ts">
  import type { Run } from "../logic/texts";
  import Icon from "./Icon.svelte";
  import Runs from "./Runs.svelte";

  /** Something good to know, beside the steps. */
  interface Props {
    title: string;
    why: readonly Run[];
  }
  const { title, why }: Props = $props();
</script>

<div class="quiet">
  <Icon name="info" size="small" />
  <div class="stack-4"><p class="strong">{title}</p><p class="small muted"><Runs runs={why} /></p></div>
</div>
