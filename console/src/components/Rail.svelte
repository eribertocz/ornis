<script lang="ts">
  import { FLOW, railSteps, type FlowStep } from "../logic/restore";
  import { around } from "../page/context";
  import Tick from "./Tick.svelte";

  /** How far the restore is (EXP-1.4): the count, the bar and the name of every step, that last from one to the next. */
  interface Props {
    now: FlowStep;
    all?: boolean;
  }
  const { now, all = false }: Props = $props();
  const { texts } = around().console;
  const at = $derived(FLOW.indexOf(now) + 1);
</script>

<nav class="rail" aria-label={$texts.say("restore.steps")}>
  <p class="between"><span class="strong">{$texts.say("restore.flow")}</span><span class="muted">{$texts.say("progress.step", { step: at, all: FLOW.length })}</span></p>
  <div class="bar" aria-hidden="true"><div class="filled" style:transform="scaleX({all ? 1 : at / FLOW.length})"></div></div>
  <ol>
    {#each railSteps(now, all, $texts) as step, index (step.key)}
      <li data-state={step.state} aria-current={step.state === "now" ? "step" : undefined}>
        <span class="mark" data-state={step.state === "done" ? "ok" : step.state} aria-hidden="true">{#if step.state === "done"}<Tick />{:else}{index + 1}{/if}</span>
        <span>{step.title}<span class="hidden">, {step.word}</span></span>
      </li>
    {/each}
  </ol>
</nav>
