<script lang="ts">
  import type { Task } from "../../generated/interface";
  import { openProblem } from "../logic/address";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";
  import Loaded from "./Loaded.svelte";
  import ProblemMessage from "./ProblemMessage.svelte";

  /** Why the way could not be opened, with the exact step (EXP-1.3). */
  interface Props {
    task: Task;
  }
  const { task }: Props = $props();
  const { texts } = around().console;
</script>

<div class="stack-16">
  <Loaded name="getAddress">
    {#snippet children(address)}
      {@const problem = openProblem(task, address, $texts)}
      {#if problem}
        <ProblemMessage problem={problem.view}>
          {#snippet more()}
            {#if problem.settings !== null}
              <a class="button plain" href={problem.settings} target="_blank" rel="noopener noreferrer">
                <Icon name="external-link" /><span class="words">{$texts.say("devices.public-settings")}</span>
              </a>
            {/if}
          {/snippet}
        </ProblemMessage>
        <div class="buttons"><a class="link" href={PATHS.address}>{$texts.say("address.only")}</a></div>
      {/if}
    {/snippet}
  </Loaded>
</div>
