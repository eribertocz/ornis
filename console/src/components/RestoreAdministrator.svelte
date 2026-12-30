<script lang="ts">
  import type { RestoreQuestion } from "../../generated/interface";
  import type { Give } from "../logic/command";
  import { nameProblem } from "../logic/invitation";
  import { roleOf } from "../logic/roles";
  import { shown } from "../logic/shown";
  import { around } from "../page/context";
  import Arrival from "./Arrival.svelte";
  import Choice from "./Choice.svelte";
  import Field from "./Field.svelte";
  import PlainButton from "./PlainButton.svelte";

  /** Nobody would manage Ornis: one of these people is named, or a new administrator is created (BKP-5.6). */
  interface Props {
    question: RestoreQuestion;
  }
  const { question }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;
  const NEW = "";
  const PASSKEY_PAGE = "/restore/administrator";
  let person = $state<string | null>(null);
  let name = $state("");
  let tried = $state(false);
  const chosen = $derived(person ?? question.people[0]?.person ?? NEW);

  async function confirm(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    tried = true;
    if (chosen === NEW && nameProblem(name, $texts) !== "") return;
    const give: Give = chosen === NEW
      ? { do: "give", order: "createRestoredAdministrator", body: { name: name.trim() } }
      : { do: "give", order: "nameRestoredAdministrator", body: { person: chosen } };
    await console.run(give);
    if (chosen === NEW && console.trouble.get() === null) console.openBeside(PASSKEY_PAGE);
  }
</script>

{#if question.registering}
  <div class="stack-16 half arrives">
    <Arrival here={false} words={$texts.say("passkey.waiting")} />
    <p>{$texts.say("passkey.beside")}</p>
    <div class="buttons"><PlainButton label={$texts.say("restore.administrator.passkey")} onpress={() => console.openBeside(PASSKEY_PAGE)} /></div>
  </div>
{:else}
  <form novalidate class="stack-24 half arrives" onsubmit={(event) => void confirm(event)}>
    <fieldset class="stack-12">
      <legend class="hidden">{$texts.say("restore.administrator.title")}</legend>
      {#each question.people as one (one.person)}
        <Choice name="administrator" title={shown(one.name)} hint={roleOf(one, $texts)} checked={chosen === one.person} onchoose={() => (person = one.person)} />
      {/each}
      <Choice name="administrator" title={$texts.say("restore.administrator.new")} checked={chosen === NEW} onchoose={() => (person = NEW)} />
    </fieldset>
    {#if chosen === NEW}
      <div class="arrives"><Field label={$texts.say("restore.administrator.new-name")} hint={$texts.say("restore.administrator.new-hint")} bind:value={name} problem={nameProblem(name, $texts)} {tried} /></div>
    {/if}
    <p class="small muted">{$texts.say("restore.people.until")}</p>
    <div class="buttons">
      <PlainButton label={$texts.say(chosen === NEW ? "restore.administrator.passkey" : "restore.administrator.name-it")} weight="primary" submits busy={$sending !== null} />
    </div>
  </form>
{/if}
