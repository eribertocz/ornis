<script lang="ts">
  import { onDestroy } from "svelte";
  import DevicesTask from "../components/DevicesTask.svelte";
  import ProblemMessage from "../components/ProblemMessage.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Shell from "../components/Shell.svelte";
  import TaskProgress from "../components/TaskProgress.svelte";
  import Waiting from "../components/Waiting.svelte";
  import { taskView } from "../logic/task";
  import { unloadedView } from "../logic/unloaded";
  import { around } from "../page/context";

  /** A task: its progress, its end, and the connection lost and found again (ARC-3.3). */
  interface Props {
    task: string;
  }
  const { task }: Props = $props();
  const { console, now } = around();
  const { texts } = console;
  // Each task has a page of its own: `App` makes a new one when the address names another.
  // svelte-ignore state_referenced_locally
  const watch = console.watch(task);
  const { watched } = watch;
  onDestroy(() => watch.close());
</script>

{#if $watched.status === "ready"}
  {@const present = { clock: $watched.task.clock, elapsed: Math.max(0, $now - $watched.at) }}
  {@const view = taskView($watched.task, present, $texts)}
  {@const devices = $watched.task.kind === "devices"}
  <Shell title={devices ? $texts.say("devices.title") : view.title} lead={devices ? $texts.say("devices.lead") : view.lead} back={view.origin} narrow={!devices}>
    {#if devices}
      <DevicesTask task={$watched.task} {view} lost={$watched.lost} onretry={() => void watch.start()} />
    {:else}
      <TaskProgress task={$watched.task} {view} lost={$watched.lost} onretry={() => void watch.start()} />
    {/if}
  </Shell>
{:else}
  <Shell title={$texts.say("home.title")} narrow>
    {#if $watched.status === "loading"}
      <Waiting />
    {:else}
      <ProblemMessage problem={unloadedView($texts)}>
        {#snippet more()}<PlainButton label={$texts.say("app.retry")} weight="primary" onpress={() => void watch.start()} />{/snippet}
      </ProblemMessage>
    {/if}
  </Shell>
{/if}
