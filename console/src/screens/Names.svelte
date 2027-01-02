<script lang="ts">
  import Arrival from "../components/Arrival.svelte";
  import Breakable from "../components/Breakable.svelte";
  import NamesPage from "../components/NamesPage.svelte";
  import NavigationRow from "../components/NavigationRow.svelte";
  import Runs from "../components/Runs.svelte";
  import { firstSteps } from "../logic/names";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** A device does not find Ornis: first what changes nothing, and then which device it is (NET-2.6). */
  const { texts } = around().console;
</script>

<NamesPage title={$texts.say("names.title")} lead={$texts.say("names.lead")}>
  {#snippet children(names)}
    <div class="split">
      <section class="stack-16">
        <h2>{$texts.say("names.first")}</h2>
        <ol class="numbers">
          {#each firstSteps(names, $texts) as step, index (index)}
            <li>
              <p><Runs runs={step.how} /></p>
              {#if step.address}<p class="strong"><Breakable text={step.address} /></p>{/if}
            </li>
          {/each}
        </ol>
        <Arrival here={false} words={$texts.say("devices.waiting")} />
      </section>
      <section class="stack-8">
        <h2>{$texts.say("names.still")}</h2>
        <p>{$texts.say("names.choose")}</p>
        <ul class="rows">
          <NavigationRow icon="laptop" title={$texts.say("names.a-computer")} hint={$texts.say("names.a-computer-hint")} to={PATHS.namesComputer} />
          <NavigationRow icon="smartphone" title={$texts.say("names.a-phone")} hint={$texts.say("names.a-phone-hint")} to={PATHS.namesRouter} />
        </ul>
      </section>
    </div>
  {/snippet}
</NamesPage>
