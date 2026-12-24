<script lang="ts">
  import { tick } from "svelte";
  import type { Session } from "../../generated/interface";
  import { shown } from "../logic/shown";
  import { LANGUAGES, Texts } from "../logic/texts";
  import { around } from "../page/context";
  import LostMessage from "./LostMessage.svelte";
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
  const { texts, speaking } = console;
  const languages = LANGUAGES.map((code) => ({ code, name: new Texts(code).say("language.name") }));

  /** Why a language was not kept is said in the page, below this dialog. */
  async function speak(code: string): Promise<void> {
    if (!(await console.speak(code))) onclose();
  }

  /** The dialog goes first: while it is there, no title behind it can receive the focus. */
  async function leave(): Promise<void> {
    onclose();
    await tick();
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
          <input type="radio" name="language" value={code} checked={$texts.language === code} onchange={() => void speak(code)} />
          <span>{#if $texts.language === code}<Tick />{/if}{name}</span>
        </label>
      {/each}
    </div>
  </fieldset>
  {#if $speaking === "lost"}<LostMessage />{/if}
  <div class="buttons end">
    <PlainButton label={$texts.say("app.close")} onpress={onclose} />
    <PlainButton label={$texts.say("console.account.sign-out")} onpress={() => void leave()} />
  </div>
</Modal>
