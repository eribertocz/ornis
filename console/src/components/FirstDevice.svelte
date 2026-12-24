<script lang="ts">
  import { firstDeviceView } from "../logic/address";
  import { lead } from "../logic/command";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Loaded from "./Loaded.svelte";
  import QrCode from "./QrCode.svelte";
  import Runs from "./Runs.svelte";
  import StateMark from "./StateMark.svelte";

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
      {@const view = firstDeviceView(address, $now - opened, $texts)}
      {#if view.code}<QrCode code={view.code} />{/if}
      <div class="arrival" class:arrived={view.arrived} role="status">
        <StateMark mark={view.arrived ? "ok" : "running"} />
        <p class="strong">{$texts.say(view.arrived ? "devices.arrived" : "devices.waiting")}</p>
      </div>
      {#if view.causes.length > 0}
        <div class="stack-8">
          <h3>{$texts.say("devices.none-yet")}</h3>
          <p>{$texts.say("devices.none-hint")}</p>
          <ol class="numbers">
            {#each view.causes as cause (cause.title)}
              <li>
                <p class="strong">{cause.title}</p>
                <p class="muted"><Runs runs={cause.step} /></p>
                {#if cause.action}<div class="buttons"><ActionButton action={cause.action} /></div>{/if}
              </li>
            {/each}
          </ol>
        </div>
      {/if}
      {#if view.code}<div class="buttons"><ActionButton action={lead($texts.say("devices.install"), PATHS.guide, "primary")} /></div>{/if}
    {/snippet}
  </Loaded>
</section>
