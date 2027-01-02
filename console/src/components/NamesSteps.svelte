<script lang="ts">
  import type { NamesStep } from "../logic/names";
  import { LONGEST_LINE, shown } from "../logic/shown";
  import { around } from "../page/context";
  import Arrival from "./Arrival.svelte";
  import Breakable from "./Breakable.svelte";
  import CopyButton from "./CopyButton.svelte";
  import Runs from "./Runs.svelte";

  /** The steps that add the names, and the device that the page waits for. */
  interface Props {
    steps: readonly NamesStep[];
  }
  const { steps }: Props = $props();
  const { texts } = around().console;
</script>

<div class="stack-24">
  <ol class="numbers">
    {#each steps as step, index (index)}
      <li>
        <p class="strong">{step.title}</p>
        {#if step.line}
          <p class="command" translate="no">{shown(step.line, LONGEST_LINE)}</p>
          <div class="buttons"><CopyButton label={$texts.say("names.line-copy")} done={$texts.say("address.copied")} text={step.line} weight="primary" /></div>
          <p class="small muted">{$texts.say("names.line-open")}</p>
        {/if}
        {#if step.how.length > 0}<p><Runs runs={step.how} /></p>{/if}
        {#if step.address}<p><Breakable text={step.address} /></p>{/if}
      </li>
    {/each}
  </ol>
  <Arrival here={false} words={$texts.say("devices.waiting")} />
</div>
