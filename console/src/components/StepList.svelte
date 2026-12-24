<script lang="ts">
  import type { StepView } from "../logic/task";
  import StateMark from "./StateMark.svelte";

  /** The steps of a task, each with its icon and its word. */
  interface Props {
    steps: readonly StepView[];
  }
  const { steps }: Props = $props();
</script>

<ul class="checks">
  {#each steps as step, index (index)}
    <li class="check" data-state={step.mark}>
      <StateMark mark={step.mark} />
      <div class="words-of">
        <p><span class="strong">{step.title}</span> <span class="label state">{step.state}</span></p>
        {#if step.detail !== ""}<p class="muted small">{step.detail}</p>{/if}
      </div>
    </li>
  {/each}
</ul>
