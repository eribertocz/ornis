<script lang="ts">
  import type { Person } from "../../generated/interface";
  import { lostCommand, passkeyView } from "../logic/people";
  import { around } from "../page/context";
  import Choice from "./Choice.svelte";
  import LostMessage from "./LostMessage.svelte";
  import Modal from "./Modal.svelte";
  import PlainButton from "./PlainButton.svelte";

  /** Which device was lost (ACS-6.4): one passkey goes, and the person stays. */
  interface Props {
    person: Person;
    onclose: () => void;
  }
  const { person, onclose }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;
  const passkeys = $derived(person.passkeys.map((one) => passkeyView(one, $texts)));
  let chosen = $state<string | null>(null);
  const lost = $derived(chosen ?? passkeys.at(-1)?.key ?? "");

  async function remove(): Promise<void> {
    await console.run(lostCommand(person, lost, $texts));
    // While the browser leaves for the fresh sign-in, the dialog waits with it.
    if (console.sending.get() !== null) return;
    onclose();
    // Without another passkey the person needs a new link, as the dialog said.
    const isLast = passkeys.length < 2 && console.trouble.get() === null;
    if (isLast) await console.run({ do: "give", order: "giveRegistrationLink", path: { person: person.person } });
  }
</script>

<Modal title={$texts.say("people.lost-title")} {onclose}>
  <p>{$texts.say("people.lost-effect", { name: person.name })}</p>
  <fieldset class="stack-12">
    <legend class="hidden">{$texts.say("people.lost-device")}</legend>
    {#each passkeys as passkey (passkey.key)}
      <Choice name="lost" title={passkey.title} hint={passkey.used} checked={lost === passkey.key} onchoose={() => (chosen = passkey.key)} />
    {/each}
  </fieldset>
  {#if passkeys.length < 2}<p>{$texts.say("people.lost-only")}</p>{/if}
  {#if person.role === "administrator" || passkeys.length < 2}<p class="small muted">{$texts.say("console.confirmation.sign-again")}</p>{/if}
  {#if $sending?.lost}<LostMessage />{/if}
  <div class="buttons end">
    <PlainButton label={$texts.say("app.cancel")} onpress={onclose} first />
    <PlainButton label={$texts.say("people.lost-go")} weight="danger" busy={$sending !== null} onpress={() => void remove()} />
  </div>
</Modal>
