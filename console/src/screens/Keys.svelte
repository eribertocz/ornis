<script lang="ts">
  import type { Keys } from "../../generated/interface";
  import Effects from "../components/Effects.svelte";
  import Field from "../components/Field.svelte";
  import Loaded from "../components/Loaded.svelte";
  import NavigationRow from "../components/NavigationRow.svelte";
  import NewCode from "../components/NewCode.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import SheetReader from "../components/SheetReader.svelte";
  import Shell from "../components/Shell.svelte";
  import { keyProblem, keysEffects, rotateCommand } from "../logic/keys";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /**
   * One button changes every internal key (SEC-5.3): nobody chooses among keys with technical names. What
   * gives people work is apart. With a local authority the key in use is needed (SEC-5.4).
   */
  const { console } = around();
  const { texts, sending } = console;
  let typed = $state("");
  let tried = $state(false);
  let isNew = $state(false);
  let key = $state<HTMLElement>();

  function rotate(keys: Keys, withRoot: boolean): void {
    tried = true;
    if (keys.needs_sheet && keyProblem(typed, $texts) !== "") {
      queueMicrotask(() => key?.querySelector("textarea")?.focus());
      return;
    }
    void console.run(rotateCommand(keys, typed, withRoot, $texts));
  }
</script>

<Shell title={$texts.say(isNew ? "keys.done" : "other.keys")} lead={$texts.say(isNew ? "keys.done-lead" : "keys.lead")} back={{ title: $texts.say("other.title"), to: PATHS.other }}>
  <Loaded name="getKeys" ontold={(keys) => (isNew = keys.new_code !== null)}>
    {#snippet children(keys)}
      {#if keys.new_code !== null}
        <NewCode {keys} />
      {:else}
        <div class="split">
          <form novalidate class="stack-24" onsubmit={(event) => {
            event.preventDefault();
            rotate(keys, false);
          }}>
            <section class="stack-16">
              <h2>{$texts.say("keys.what")}</h2>
              <Effects effects={keysEffects(keys, $texts)} />
            </section>
            {#if keys.needs_sheet}
              <div class="stack-16" bind:this={key}>
                <SheetReader onread={(read) => (typed = read ?? typed)} />
                <p class="muted">{$texts.say("keys.sheet")}</p>
                <Field label={$texts.say("sheet.key")} long bind:value={typed} problem={keyProblem(typed, $texts)} {tried} />
                <p><a class="link" href={PATHS.recoveryKey}>{$texts.say("recovery-key.lost.link")}</a></p>
              </div>
            {/if}
            <div class="buttons"><PlainButton label={$texts.say("keys.go")} weight="primary" submits busy={$sending !== null} /></div>
          </form>
          <section class="stack-16">
            <h2>{$texts.say("keys.apart")}</h2>
            <ul class="rows">
              <NavigationRow icon="key" title={$texts.say("keys.recovery")} hint={$texts.say("keys.recovery-hint")} to={PATHS.recoveryKey} />
              {#if keys.needs_sheet}<NavigationRow icon="smartphone" title={$texts.say("keys.root")} hint={$texts.say("keys.root-hint")} onpress={() => rotate(keys, true)} />{/if}
            </ul>
          </section>
        </div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
