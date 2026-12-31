<script lang="ts">
  import { tick } from "svelte";
  import type { Session } from "../../generated/interface";
  import { PATHS } from "../logic/pages";
  import { shown } from "../logic/shown";
  import { LANGUAGES, Texts } from "../logic/texts";
  import { around } from "../page/context";
  import LostMessage from "./LostMessage.svelte";
  import Modal from "./Modal.svelte";
  import PlainButton from "./PlainButton.svelte";
  import NavigationRow from "./NavigationRow.svelte";
  import Segments from "./Segments.svelte";

  /** The account of the person: the language (EXP-4.4) and the way out. */
  interface Props {
    session: Session;
    onclose: () => void;
  }
  const { session, onclose }: Props = $props();
  const { console } = around();
  const { texts, speaking } = console;
  const languages = LANGUAGES.map((code) => ({ value: code, label: new Texts(code).say("language.name"), language: code }));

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
  <Segments legend={$texts.say("console.account.language")} options={languages} value={$texts.language} onchoose={(code) => void speak(code)} />
  {#if console.pages.has(PATHS.passkey)}<ul class="rows"><NavigationRow icon="key-round" title={$texts.say("passkey.own")} hint={$texts.say("passkey.own-hint")} to={PATHS.passkey} /></ul>{/if}
  {#if $speaking === "lost"}<LostMessage />{/if}
  <div class="buttons end">
    <PlainButton label={$texts.say("app.close")} onpress={onclose} />
    <PlainButton label={$texts.say("console.account.sign-out")} onpress={() => void leave()} />
  </div>
</Modal>
