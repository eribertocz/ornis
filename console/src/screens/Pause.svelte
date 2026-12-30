<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Effects from "../components/Effects.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Shell from "../components/Shell.svelte";
  import { lead } from "../logic/command";
  import { pauseView } from "../logic/home";
  import { PATHS } from "../logic/pages";
  import { pauseEffects, pauseNow } from "../logic/pause";
  import { around } from "../page/context";

  /** The pause (PRC-3.2): what stops, what goes on and how to come back, and no question. */
  const { texts } = around().console;
</script>

<Shell title={$texts.say("other.pause")} lead={$texts.say("other.pause-hint")} back={{ title: $texts.say("other.title"), to: PATHS.other }} narrow>
  <Loaded name="getInstallation">
    {#snippet children(installation, present)}
      {@const paused = pauseView(installation, present, $texts)}
      {#if paused}
        <section class="panel stack-16">
          <h2>{paused.title}</h2>
          <p class="muted">{paused.began}</p>
          <p>{paused.why}</p>
          <div class="buttons"><ActionButton action={paused.resume} icon="play" /></div>
        </section>
      {:else}
        <Effects effects={pauseEffects(installation, $texts)} />
        <div class="buttons">
          <ActionButton action={pauseNow($texts)} />
          <ActionButton action={lead($texts.say("app.cancel"), PATHS.other, "ghost")} />
        </div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
