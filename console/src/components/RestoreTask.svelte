<script lang="ts">
  import type { Task } from "../../generated/interface";
  import { partialCommand } from "../logic/restore";
  import type { TaskView } from "../logic/task";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Loaded from "./Loaded.svelte";
  import LostMessage from "./LostMessage.svelte";
  import Rail from "./Rail.svelte";
  import RestoreAdministrator from "./RestoreAdministrator.svelte";
  import RestoreOutcome from "./RestoreOutcome.svelte";
  import RestorePeople from "./RestorePeople.svelte";
  import TaskProgress from "./TaskProgress.svelte";

  /** A restore while it runs: its steps, what it waits for a person to say, and how it ended (BKP-5.6, BKP-5.7). */
  interface Props {
    task: Task;
    view: TaskView;
    lost: boolean;
    onretry: () => void;
  }
  const { task, view, lost, onretry }: Props = $props();
  const { texts } = around().console;
</script>

<Rail now={view.good ? "ready" : task.question === null ? "confirm" : "people"} all={view.good} />
{#if task.state === "running" && task.question !== null}
  {#if lost}<LostMessage why={$texts.say("console.task.goes-on-retry")} {onretry} />{/if}
  <Loaded name="getRestore" every={5000}>
    {#snippet children({ question })}
      {#if question?.about === "people"}<RestorePeople {question} />{:else if question}<RestoreAdministrator {question} />{/if}
    {/snippet}
  </Loaded>
{:else if view.good}
  <Loaded name="getRestore" every={null}>
    {#snippet children({ outcome })}
      {#if outcome?.task === task.task}<RestoreOutcome {outcome} />{/if}
    {/snippet}
  </Loaded>
{:else}
  <TaskProgress {task} {view} {lost} {onretry} />
  {#if task.state === "failed"}
    <!-- Never the first offer: only after this try stopped because of that part (BKP-5.13). -->
    <Loaded name="getRestore" every={null}>
      {#snippet children(restore)}
        {@const partial = partialCommand(restore, task.kind, $texts)}
        {#if partial}
          <section class="stack-8 arrives">
            <h2>{$texts.say("restore.partial-title")}</h2>
            <div class="buttons"><ActionButton action={partial} /></div>
          </section>
        {/if}
      {/snippet}
    </Loaded>
  {/if}
{/if}
