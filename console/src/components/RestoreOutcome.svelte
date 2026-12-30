<script lang="ts">
  import type { RestoreOutcome } from "../../generated/interface";
  import { lead } from "../logic/command";
  import { PATHS } from "../logic/pages";
  import { outcomeView } from "../logic/restore";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Breakable from "./Breakable.svelte";
  import Told from "./Told.svelte";

  /** How a restore ended (BKP-5.11 to BKP-5.13): who has something no more, what came from the file, and where what was here is. */
  interface Props {
    outcome: RestoreOutcome;
  }
  const { outcome }: Props = $props();
  const { console } = around();
  const { texts } = console;
  const view = $derived(outcomeView(outcome, $texts));
</script>

<div class="stack-24 half arrives">
  <Told tone="positive" title={$texts.say("restore.done-title")} why={$texts.say("restore.done-why")} />
  <p class="address"><Breakable text={view.address} /></p>
  {#if view.notGiven.length > 0}
    <Told tone="warning" title={$texts.say("people.title")} why={$texts.say("restore.not-given")}>
      <ul class="points">{#each view.notGiven as name, index (index)}<li class="strong">{name}</li>{/each}</ul>
      <div class="buttons"><ActionButton action={lead($texts.say("people.title"), PATHS.people)} /></div>
    </Told>
  {/if}
  {#if view.fromBackup.length > 0}
    <section class="stack-8">
      <p>{$texts.say("restore.from-backup")}</p>
      <ul class="points">{#each view.fromBackup as part, index (index)}<li>{part}</li>{/each}</ul>
    </section>
  {/if}
  {#if view.kept !== ""}<p class="muted"><Breakable text={view.kept} /></p>{/if}
  <div class="buttons">
    <ActionButton action={lead($texts.say("restore.open"), PATHS.home, "primary")} />
    {#if !view.partial && outcome.archive !== null}<ActionButton action={lead($texts.say("restore.undo"), PATHS.restore, "ghost")} />{/if}
  </div>
</div>
