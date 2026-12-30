<script lang="ts">
  import type { RestoreQuestion } from "../../generated/interface";
  import { roleOf } from "../logic/roles";
  import { shown } from "../logic/shown";
  import { around } from "../page/context";
  import Choice from "./Choice.svelte";
  import PlainButton from "./PlainButton.svelte";

  /** Nobody knows who was taken away after the backup: a person says it, and until then no service opens (BKP-5.6). */
  interface Props {
    question: RestoreQuestion;
  }
  const { question }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;
  let removed = $state<readonly string[]>([]);
  const mark = (person: string, stays: boolean): void => {
    removed = stays ? removed.filter((one) => one !== person) : [...removed, person];
  };

  function confirm(event: SubmitEvent): void {
    event.preventDefault();
    void console.run({ do: "give", order: "confirmRestoredPeople", body: { removed } });
  }
</script>

<form novalidate class="stack-24 half arrives" onsubmit={confirm}>
  <fieldset class="stack-12">
    <legend class="hidden">{$texts.say("restore.step.people")}</legend>
    {#each question.people as person (person.person)}
      <Choice name="people" many title={shown(person.name)} hint={roleOf(person, $texts)} checked={!removed.includes(person.person)} onchoose={(stays) => mark(person.person, stays)} />
    {/each}
  </fieldset>
  <p class="small muted">{$texts.say("restore.people.until")}</p>
  <div class="buttons"><PlainButton label={$texts.say("restore.people.go")} weight="primary" submits busy={$sending !== null} /></div>
</form>
