<script lang="ts">
  import type { Keys } from "../../generated/interface";
  import { command, lead } from "../logic/command";
  import { keyProblem, lostStep, newKeyCommand } from "../logic/keys";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";
  import { copy } from "../page/hand";
  import ActionButton from "./ActionButton.svelte";
  import Arrival from "./Arrival.svelte";
  import Field from "./Field.svelte";
  import Loaded from "./Loaded.svelte";
  import PlainButton from "./PlainButton.svelte";
  import SheetReader from "./SheetReader.svelte";
  import Shell from "./Shell.svelte";
  import Told from "./Told.svelte";

  /**
   * What allows a new recovery key (BKP-2.11): the one in use, scanned or typed; or, when it is lost, one
   * step on the computer of Ornis, after which this page goes on by itself.
   */
  const { console } = around();
  const { texts, sending } = console;
  const EVERY = 3000;
  let typed = $state("");
  let tried = $state(false);
  let lost = $state(false);
  let copied = $state(false);
  let form = $state<HTMLFormElement>();

  function create(event: SubmitEvent, keys: Keys): void {
    event.preventDefault();
    tried = true;
    if (keyProblem(typed, $texts) === "") void console.run(newKeyCommand(keys, typed, $texts));
    else queueMicrotask(() => form?.querySelector("textarea")?.focus());
  }

  async function copyCommand(text: string): Promise<void> {
    copied = await copy(text);
    if (!copied) console.tell($texts.say("address.copy-refused"));
  }
</script>

<Shell title={$texts.say(lost ? "recovery-key.lost.title" : "keys.recovery")} lead={lost ? "" : $texts.say("recovery-key.lead")} back={{ title: $texts.say("other.keys"), to: PATHS.keys }}>
  <Loaded name="getKeys" every={EVERY}>
    {#snippet children(keys)}
      {@const allowed = keys.lost.allowed}
      {#if lost && !allowed}
        <section class="stack-16 arrives">
          <p class="measure">{lostStep(keys, $texts)}</p>
          <div class="buttons">
            <PlainButton label={$texts.say("recovery-key.lost.copy")} icon="copy" weight="primary" done={copied ? $texts.say("app.copied") : ""} onpress={() => void copyCommand(keys.lost.command)} />
            <PlainButton label={$texts.say("app.back")} icon="chevron-left" weight="ghost" onpress={() => (lost = false)} />
          </div>
          <div class="half"><Arrival here={false} words={$texts.say("recovery-key.lost.waiting")} /></div>
          <p class="muted measure">{$texts.say("recovery-key.lost.why")}</p>
        </section>
      {:else}
        <Told tone="warning" title={$texts.say("recovery-key.earlier")} why={$texts.say("recovery-key.earlier-why")} />
        {#if allowed}
          <div class="stack-16 arrives">
            <div class="half"><Arrival here words={$texts.say("recovery-key.lost.allowed")} /></div>
            <div class="buttons">
              <ActionButton action={command($texts.say("recovery-key.create"), newKeyCommand(keys, null, $texts), "primary")} />
              <ActionButton action={lead($texts.say("app.cancel"), PATHS.keys, "ghost")} />
            </div>
          </div>
        {:else}
          <form novalidate class="stack-24 arrives" bind:this={form} onsubmit={(event) => create(event, keys)}>
            <div class="stack-4">
              <h2>{$texts.say("recovery-key.in-use")}</h2>
              <p class="muted">{$texts.say("recovery-key.in-use-lead")}</p>
            </div>
            <div class="split">
              <SheetReader onread={(read) => (typed = read ?? typed)} />
              <div class="stack-16">
                <p class="muted">{$texts.say("restore.type")}</p>
                <Field label={$texts.say("sheet.key")} long bind:value={typed} problem={keyProblem(typed, $texts)} {tried} />
                <div><button type="button" class="link" onclick={() => (lost = true)}>{$texts.say("recovery-key.lost.link")}</button></div>
              </div>
            </div>
            <div class="buttons">
              <PlainButton label={$texts.say("recovery-key.create")} weight="primary" submits busy={$sending !== null} />
              <ActionButton action={lead($texts.say("app.cancel"), PATHS.keys, "ghost")} />
            </div>
          </form>
        {/if}
      {/if}
    {/snippet}
  </Loaded>
</Shell>
