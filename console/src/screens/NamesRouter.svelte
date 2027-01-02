<script lang="ts">
  import Breakable from "../components/Breakable.svelte";
  import CopyButton from "../components/CopyButton.svelte";
  import Hint from "../components/Hint.svelte";
  import NamesPage from "../components/NamesPage.svelte";
  import NamesSteps from "../components/NamesSteps.svelte";
  import { routerSteps } from "../logic/names";
  import { around } from "../page/context";

  /** A phone keeps no names, so they go in the router; some phones never ask it, and the page says so (NET-2.6, 3). */
  const { texts } = around().console;
</script>

<NamesPage title={$texts.say("names.router")} lead={$texts.say("names.router-lead")} steps>
  {#snippet children(names)}
    <div class="split">
      <NamesSteps steps={routerSteps(names, $texts)} />
      <div class="stack-24">
        <section class="stack-8">
          <h2>{$texts.say("names.all")}</h2>
          <ul class="stack-8">
            {#each names.names as name (name)}<li class="command" translate="no"><Breakable text={name} /></li>{/each}
          </ul>
          <div class="buttons"><CopyButton label={$texts.say("names.copy")} done={$texts.say("names.copied")} text={names.names.join("\n")} /></div>
        </section>
        <Hint title={$texts.say("names.no")} why={$texts.runs("names.no-why")} />
      </div>
    </div>
  {/snippet}
</NamesPage>
