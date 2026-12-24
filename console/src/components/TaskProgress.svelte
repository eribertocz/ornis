<script lang="ts">
  import type { Task } from "../../generated/interface";
  import { lostView, type TaskView } from "../logic/task";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import LostMessage from "./LostMessage.svelte";
  import ProblemMessage from "./ProblemMessage.svelte";
  import ProgressBar from "./ProgressBar.svelte";
  import StepList from "./StepList.svelte";

  /** How far a task is, or how it ended. */
  interface Props {
    task: Task;
    view: TaskView;
    lost: boolean;
    onretry: () => void;
  }
  const { task, view, lost, onretry }: Props = $props();
  const { texts, entrance } = around().console;
  const network = $derived($entrance.status === "in" ? $entrance.session.network : null);
  // What is said aloud: the step and the end, not each second of the time left.
  const said = $derived(view.ended ? `${view.title}. ${view.settled}` : view.progress.step);
</script>

<p class="hidden" role="status">{said}</p>
{#if lost}
  {@const last = lostView(task, { clock: task.clock, elapsed: 0 }, network, $texts)}
  <LostMessage why={last.why} check={last.check} {onretry} />
  <div class="stack-8">
    <p class="small muted">{last.lastKnown}</p>
    <p class="strong">{last.step}</p>
    <ProgressBar progress={view.progress} />
  </div>
{:else}
  {#if view.problem}<ProblemMessage problem={view.problem} />{/if}
  {#if view.interruption !== ""}<p>{view.interruption}</p>{/if}
  {#if !view.ended || view.good}
    <div class="stack-24" class:good={view.good}>
      <div class="stack-8">
        <p class="between"><span class="title-2">{view.ended ? view.settled : view.progress.step}</span><span class="muted">{view.progress.left}</span></p>
        <ProgressBar progress={view.progress} />
      </div>
      <StepList steps={view.steps} />
    </div>
  {/if}
  {#if view.promise !== ""}<p class="muted">{view.promise}</p>{/if}
  <div class="buttons"><ActionButton action={view.back} /></div>
{/if}
