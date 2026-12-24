<script lang="ts">
  import type { Progress } from "../logic/task";

  /** How far a task is. */
  interface Props {
    progress: Progress;
  }
  const { progress }: Props = $props();
</script>

<div class="bar" role="progressbar" aria-label={progress.label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(progress.part * 100)}>
  <div class="filled" style:transform="scaleX({progress.part})"></div>
</div>
