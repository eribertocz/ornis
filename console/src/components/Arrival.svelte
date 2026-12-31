<script lang="ts">
  import StateMark from "./StateMark.svelte";

  /** What the page waits for, and that it came: the same place, said aloud when it changes. */
  interface Props {
    here: boolean;
    words: string;
  }
  const { here, words }: Props = $props();
</script>

<div class="arrival" class:arrived={here} role="status">
  <StateMark mark={here ? "ok" : "running"} />
  <p class="strong">{words}</p>
</div>
