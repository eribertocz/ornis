<script lang="ts">
  import type { Keys } from "../../generated/interface";
  import { newCodeView } from "../logic/keys";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Fingerprint from "./Fingerprint.svelte";
  import Paper from "./Paper.svelte";
  import PlainButton from "./PlainButton.svelte";

  /** The new check code, until its sheet is kept (BKP-2.6). Nothing is typed to prove it: it is no secret. */
  interface Props {
    keys: Keys;
  }
  const { keys }: Props = $props();
  const { texts, entrance } = around().console;
  let printing = $state(false);
  const view = $derived(newCodeView(keys, $texts));
  const organization = $derived($entrance.status === "in" ? $entrance.session.organization : "");
</script>

{#if view !== null && printing && keys.new_code !== null}
  <Paper groups={null} fingerprint={keys.new_code.fingerprint} pairs={view.groups} {organization} day={view.day} onback={() => (printing = false)} />
{:else if view !== null}
  <div class="split sheet-first arrives">
    <section class="sheet" aria-labelledby="new-code">
      <header class="between">
        <div><p class="brand" translate="no">Ornis</p><h2 id="new-code">{$texts.say("keys.new-code")}</h2></div>
        <p class="small muted dated"><span>{organization}</span> <span>{view.day}</span></p>
      </header>
      <Fingerprint groups={view.groups} />
      <footer class="small muted">{$texts.say("keys.new-code-for")}</footer>
    </section>
    <div class="stack-16">
      <div class="buttons"><PlainButton label={$texts.say("keys.print-sheet")} icon="printer" onpress={() => (printing = true)} /></div>
      <p>{$texts.say("keys.keep")}</p>
      <p class="small muted">{$texts.say("keys.no-secret")}</p>
      <div class="buttons"><ActionButton action={view.keep} /></div>
      {#if view.still.length > 0}
        <div class="stack-8">
          <h3>{$texts.say("keys.still")}</h3>
          <ul class="points">{#each view.still as words, index (index)}<li>{words}</li>{/each}</ul>
        </div>
      {/if}
    </div>
  </div>
{/if}
