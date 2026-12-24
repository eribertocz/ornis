<script lang="ts">
  import type { Question } from "../logic/dialogs";
  import { around } from "../page/context";
  import LostMessage from "./LostMessage.svelte";
  import Modal from "./Modal.svelte";
  import PlainButton from "./PlainButton.svelte";

  /** A question before an action with an effect (EXP-3.2). */
  interface Props {
    question: Question;
  }
  const { question }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;

  function go(): void {
    if ("command" in question.go.target) void console.run(question.go.target.command);
  }
</script>

<Modal title={question.title} onclose={() => console.dismiss()}>
  {#each question.effects as effect, index (index)}<p>{effect}</p>{/each}
  {#if question.note !== ""}<p class="small muted">{question.note}</p>{/if}
  {#if $sending?.lost}<LostMessage />{/if}
  <div class="buttons end">
    <PlainButton label={$texts.say("app.cancel")} onpress={() => console.dismiss()} first={question.careful} />
    <PlainButton label={$sending === null ? question.go.label : question.waiting} weight={question.go.weight} busy={$sending !== null} onpress={go} />
  </div>
</Modal>
