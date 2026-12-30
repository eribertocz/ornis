<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import FirstDevice from "../components/FirstDevice.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Shell from "../components/Shell.svelte";
  import StepList from "../components/StepList.svelte";
  import { openView } from "../logic/address";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** From this computer to other devices (NET-1.6): what will change, before anything does. */
  const { texts } = around().console;
</script>

<Shell title={$texts.say("devices.title")} lead={$texts.say("devices.lead")} back={{ title: $texts.say("address.title"), to: PATHS.address }}>
  <Loaded name="getAddress">
    {#snippet children(address)}
      {#if address.devices === "others"}
        <FirstDevice />
      {:else}
        {@const view = openView(address, $texts)}
        <div class="split">
          <StepList steps={view.steps} />
          <section class="stack-16">
            <h2>{$texts.say("devices.change")}</h2>
            <p>{view.hint}</p>
            <p>{$texts.say("address.open-stops")}</p>
            <p class="small muted">{$texts.say("devices.confirm")}</p>
            <div class="buttons"><ActionButton action={view.action} /></div>
          </section>
        </div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
