<script lang="ts">
  import type { Task } from "../../generated/interface";
  import type { TaskView } from "../logic/task";
  import DevicesProblem from "./DevicesProblem.svelte";
  import FirstDevice from "./FirstDevice.svelte";
  import LostMessage from "./LostMessage.svelte";
  import StepList from "./StepList.svelte";
  import ProgressBar from "./ProgressBar.svelte";
  import ProblemMessage from "./ProblemMessage.svelte";
  import ActionButton from "./ActionButton.svelte";
  import { around } from "../page/context";

  /** The way to other devices while it is opened (NET-1.6), in the same place as the question. */
  interface Props {
    task: Task;
    view: TaskView;
    lost: boolean;
    onretry: () => void;
  }
  const { task, view, lost, onretry }: Props = $props();
  const { texts } = around().console;
</script>

<p class="hidden" role="status">{view.ended ? view.settled : view.progress.step}</p>
{#if lost}<LostMessage why={$texts.say("console.task.goes-on-retry")} {onretry} />{/if}
<div class="split">
  <StepList steps={view.steps} />
  {#if view.good}
    <FirstDevice />
  {:else if task.state === "failed"}
    <DevicesProblem {task} />
  {:else}
    <section class="stack-16">
      {#if view.problem}<ProblemMessage problem={view.problem} />{/if}
      {#if view.interruption !== ""}<p>{view.interruption}</p>{/if}
      {#if view.ended}
        <div class="buttons"><ActionButton action={view.back} /></div>
      {:else}
        <p class="between"><span class="title-2">{view.progress.step}</span><span class="muted">{view.progress.left}</span></p>
        <ProgressBar progress={view.progress} />
        <p class="muted">{view.promise}</p>
      {/if}
    </section>
  {/if}
</div>
