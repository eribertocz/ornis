<script lang="ts">
  import type { RestoreUndo } from "../../generated/interface";
  import { sheetProblems, undoCommand, undoView, undoWithout, type TypedSheet } from "../logic/restore";
  import type { Command } from "../logic/command";
  import type { Present } from "../logic/time";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Breakable from "./Breakable.svelte";
  import Field from "./Field.svelte";
  import PlainButton from "./PlainButton.svelte";
  import SheetReader from "./SheetReader.svelte";

  /** The way back from the last restore (BKP-5.5), which asks for the sheet only when the keys changed since. */
  interface Props {
    undo: RestoreUndo;
    /** The part that stopped the last try, because nobody can read it (BKP-5.13). */
    unreadable: string | null;
    present: Present;
  }
  const { undo, unreadable, present }: Props = $props();
  const { console } = around();
  const { texts } = console;
  let key = $state("");
  let code = $state("");
  let tried = $state(false);
  const view = $derived(undoView(undo, present, $texts));
  const problems = $derived(sheetProblems(key, code, $texts));

  /** Asks what `question` says, once the sheet is right. */
  function go(question: (sheet: TypedSheet) => Command): void {
    tried = true;
    if (!view.needsSheet) void console.run(question(null));
    else if (problems.key === "" && problems.code === "") void console.run(question({ key, code }));
  }

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    go((sheet) => undoCommand(undo, sheet, present, $texts));
  }
</script>

<form novalidate class="panel stack-16" onsubmit={submit}>
  <h2>{$texts.say("restore.undo")}</h2>
  <p>{view.hint}</p>
  <p class="small muted"><Breakable text={view.file} /></p>
  {#if view.needsSheet}
    <p>{$texts.say("restore.undo-sheet")}</p>
    <div class="split">
      <SheetReader onread={(read, check) => ([key, code] = [read ?? key, check])} />
      <div class="stack-16">
        <Field label={$texts.say("restore.key")} long bind:value={key} problem={problems.key} {tried} />
        <Field label={$texts.say("restore.code")} long bind:value={code} problem={problems.code} {tried} />
      </div>
    </div>
  {/if}
  <div class="buttons">
    <PlainButton label={$texts.say("restore.undo")} icon="undo-2" submits />
    {#if unreadable !== null}<PlainButton label={$texts.say("restore.partial-go")} onpress={() => go((sheet) => undoWithout(unreadable, sheet, $texts))} />{/if}
    <ActionButton action={view.remove} />
  </div>
</form>
