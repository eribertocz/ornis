<script lang="ts">
  import Hint from "../components/Hint.svelte";
  import NamesPage from "../components/NamesPage.svelte";
  import NamesSteps from "../components/NamesSteps.svelte";
  import Runs from "../components/Runs.svelte";
  import Segments from "../components/Segments.svelte";
  import { COMPUTER_NAMES, COMPUTERS, computerSteps, type Computer } from "../logic/names";
  import { around } from "../page/context";

  /** One line for the terminal of the other computer, which adds the names to it (NET-2.6, 2). */
  const { texts } = around().console;
  let system = $state<Computer>("windows");
  const systems = $derived(COMPUTERS.map((value) => ({ value, label: $texts.say(COMPUTER_NAMES[value]) })));
</script>

<NamesPage title={$texts.say("names.computer")} lead={$texts.say("names.computer-lead")} steps>
  {#snippet children(names)}
    {@const address = names.address ?? ""}
    <div class="half"><Segments legend={$texts.say("names.system")} quiet options={systems} value={system} onchoose={(chosen) => (system = chosen)} /></div>
    <div class="split">
      <NamesSteps steps={computerSteps(names, system, $texts)} />
      <div class="stack-24">
        <section class="stack-8">
          <h2>{$texts.say("names.does")}</h2>
          <p><Runs runs={$texts.runs("names.does-how", { address })} /></p>
        </section>
        <Hint title={$texts.say("names.fixed")} why={$texts.runs("names.fixed-how", { address })} />
      </div>
    </div>
  {/snippet}
</NamesPage>
