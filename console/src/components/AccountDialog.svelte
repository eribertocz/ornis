<script lang="ts">
  import type { Session } from "../../generated/interface";
  import { shown } from "../logic/shown";
  import { LANGUAGES, Texts } from "../logic/texts";
  import { around } from "../page/context";
  import Modal from "./Modal.svelte";
  import PlainButton from "./PlainButton.svelte";
  import Tick from "./Tick.svelte";

  /** The account of the person: the language (EXP-4.4) and the way out. */
  interface Props {
    session: Session;
    onclose: () => void;
  }
  const { session, onclose }: Props = $props();
  const { console } = around();
  const { texts } = console;
  const languages = LANGUAGES.map((code) => ({ code, name: new Texts(code).say("language.name") }));

  function leave(): void {
    onclose();
    void console.signOut();
  }
</script>

<Modal title={$texts.say("console.account.title")} {onclose}>
  <p class="strong">{shown(session.name)}</p>
  <fieldset class="stack-8">
    <legend class="small">{$texts.say("console.account.language")}</legend>
    <div class="options">
      {#each languages as { code, name } (code)}
        <label class="option" lang={code}>
          <input type="radio" name="language" value={code} checked={$texts.language === code} onchange={() => void console.speak(code)} />
          <span>{#if $texts.language === code}<Tick />{/if}{name}</span>
        </label>
      {/each}
    </div>
  </fieldset>
  <div class="buttons end">
    <PlainButton label={$texts.say("app.close")} onpress={onclose} />
    <PlainButton label={$texts.say("console.account.sign-out")} onpress={leave} />
  </div>
</Modal>
