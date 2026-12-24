<script lang="ts">
  import type { Snippet } from "svelte";
  import { administers } from "../logic/console";
  import type { ProblemView } from "../logic/problem";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Breakable from "./Breakable.svelte";
  import Icon from "./Icon.svelte";
  import Steps from "./Steps.svelte";

  /** An error: what happened, what to do, and its code beside the text (EXP-4.1). */
  interface Props {
    problem: ProblemView;
    /** More buttons, before those of the error. */
    more?: Snippet;
  }
  const { problem, more }: Props = $props();
  const { texts, entrance } = around().console;
  // No button leads who only reads the record to a page that is not theirs (ADM-2.5).
  const actions = $derived(administers($entrance) ? problem.actions : problem.actions.filter(({ target }) => "command" in target));
</script>

<div class="message {problem.tone}" role="alert">
  <Icon name={problem.icon} />
  <div>
    {#if problem.tone === "negative"}<p class="label word">{$texts.say("app.error")}</p>{/if}
    <h2>{problem.happened}</h2>
    {#if problem.why !== ""}<p>{problem.why}</p>{/if}
    {#if problem.steps.length > 0}
      <p class="strong">{$texts.say("app.what-to-do")}</p>
      <Steps steps={problem.steps} />
    {/if}
    {#if actions.length > 0 || more}
      <div class="buttons">
        {@render more?.()}
        {#each actions as action, index (index)}<ActionButton {action} />{/each}
      </div>
    {/if}
    {#if problem.code !== ""}
      <p class="label">
        {$texts.say("app.support-code")}: <Breakable text={problem.code} />
        {#if problem.identifier !== ""}<span class="identifier"><Breakable text={problem.identifier} /></span>{/if}
      </p>
      {#if problem.detail}<p class="label muted">{problem.detail}</p>{/if}
    {/if}
  </div>
</div>
