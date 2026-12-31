<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Breakable from "../components/Breakable.svelte";
  import Fingerprint from "../components/Fingerprint.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import QrCode from "../components/QrCode.svelte";
  import Runs from "../components/Runs.svelte";
  import Segments from "../components/Segments.svelte";
  import Shell from "../components/Shell.svelte";
  import Told from "../components/Told.svelte";
  import { lead } from "../logic/command";
  import { guideView, type System } from "../logic/guide";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** The certificate on another device, with the real steps of its system (NET-2.4). */
  const { texts } = around().console;
  let system = $state<System>("android");
  const systems = $derived([
    { value: "android", label: $texts.say("guide.android"), icon: "smartphone" },
    { value: "windows", label: $texts.say("guide.windows"), icon: "laptop" },
  ] as const);
</script>

<Shell title={$texts.say("guide.title")} lead={$texts.say("guide.lead")} back={{ title: $texts.say("address.title"), to: PATHS.address }}>
  <Loaded name="getAddress">
    {#snippet children(address)}
      {@const view = guideView(address, system, $texts)}
      {#if view === null}
        <Told tone="warning" title={$texts.say("address.only")} why={$texts.say("address.only-hint")}>
          <div class="buttons"><ActionButton action={lead($texts.say("address.allow"), PATHS.devices, "primary")} /></div>
        </Told>
      {:else}
        <div class="half"><Segments legend={$texts.say("guide.system")} quiet options={systems} value={system} onchoose={(chosen) => (system = chosen)} /></div>
        <div class="split side-first">
          {#key system}
            <div class="stack-24 arrives">
              <ol class="numbers">
                {#each view.steps as step, index (index)}
                  <li>
                    <p class="strong">{step.title}</p>
                    {#if step.how.length > 0}<p><Runs runs={step.how} /></p>{/if}
                    {#if step.address}<p class="strong"><Breakable text={step.address} /></p>{/if}
                    {#if step.fingerprint}<Fingerprint groups={step.fingerprint} />{/if}
                    {#if step.then}<p><Runs runs={step.then} /></p>{/if}
                  </li>
                {/each}
              </ol>
              {#if view.normal}
                <div class="quiet">
                  <Icon name="info" size="small" />
                  <div class="stack-4"><p class="strong">{view.normal.title}</p><p class="small muted">{view.normal.why}</p></div>
                </div>
              {/if}
            </div>
          {/key}
          <div><QrCode code={view.code} /></div>
        </div>
        <div class="buttons"><ActionButton action={lead($texts.say("app.finished"), PATHS.address, "primary")} /></div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
