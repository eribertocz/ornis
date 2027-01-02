<script lang="ts">
  import { firstDeviceView } from "../logic/address";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Arrival from "./Arrival.svelte";
  import Loaded from "./Loaded.svelte";
  import QrCode from "./QrCode.svelte";
  import Runs from "./Runs.svelte";

  /** The proof with a real device (INS-5.5): the code, its arrival, and the causes when none comes. */
  const { console, now } = around();
  const { texts } = console;
  const opened = console.seconds();
  const EVERY = 5000;
</script>

<section class="stack-16">
  <h2 tabindex="-1">{$texts.say("devices.first")}</h2>
  <p>{$texts.say("devices.first-hint")}</p>
  <Loaded name="getAddress" every={EVERY}>
    {#snippet children(address)}
      {@const view = firstDeviceView(address, $now - opened, console.pages, $texts)}
      {#if view.code}<QrCode code={view.code} />{/if}
      <Arrival here={view.arrived} words={$texts.say(view.arrived ? "devices.arrived" : "devices.waiting")} />
      {#if view.causes.length > 0}
        <div class="stack-8">
          <h3>{$texts.say("devices.none-yet")}</h3>
          <p>{$texts.say("devices.none-hint")}</p>
          <ol class="numbers">
            {#each view.causes as cause, index (index)}
              <li>
                <p class="strong">{cause.title}</p>
                <p class="muted"><Runs runs={cause.step} /></p>
                {#if cause.action}<div class="buttons"><ActionButton action={cause.action} /></div>{/if}
              </li>
            {/each}
          </ol>
        </div>
      {/if}
      {#if view.install}<div class="buttons"><ActionButton action={view.install} /></div>{/if}
    {/snippet}
  </Loaded>
</section>
