<script lang="ts">
  import type { CheckedFile, RestoreFile, RestoreFiles } from "../../generated/interface";
  import { checkCommand, latest, refusal, sheetProblems } from "../logic/restore";
  import { around } from "../page/context";
  import Field from "./Field.svelte";
  import FileQuestion from "./FileQuestion.svelte";
  import Icon from "./Icon.svelte";
  import PlainButton from "./PlainButton.svelte";
  import ProblemMessage from "./ProblemMessage.svelte";
  import SheetReader from "./SheetReader.svelte";

  /** The file, and what its sheet says, scanned or typed (BKP-5.1). Nothing is touched until both are right. */
  interface Props {
    files: RestoreFiles;
    /** What was typed: it stays while the file is read, and when it is refused. */
    typed: { key: string; code: string };
    chosen: RestoreFile | null | undefined;
    checked: CheckedFile | null;
    onchoose: (file: RestoreFile | null) => void;
  }
  const { files, typed = $bindable(), chosen, checked, onchoose }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;
  let tried = $state(false);
  let form = $state<HTMLFormElement>();
  const file = $derived(chosen === undefined ? latest(files.files) : chosen);
  const problems = $derived(sheetProblems(typed.key, typed.code, $texts));
  const refused = $derived(refusal(checked, $texts));

  function go(event: SubmitEvent): void {
    event.preventDefault();
    tried = true;
    if (file !== null && problems.key === "" && problems.code === "") void console.run(checkCommand(file, typed.key, typed.code));
    else queueMicrotask(() => form?.querySelector<HTMLElement>(file === null ? "input" : "[aria-invalid=true]")?.focus());
  }
</script>

{#if refused}<div class="arrives"><ProblemMessage problem={refused} /></div>{/if}
<form novalidate class="stack-24" bind:this={form} onsubmit={go}>
  <div class="split">
    <div class="stack-24">
      <FileQuestion {files} chosen={file} {onchoose} />
      <SheetReader onread={(key, code) => {
        if (key !== null) typed.key = key;
        typed.code = code;
      }} />
    </div>
    <div class="stack-16">
      <p class="muted">{$texts.say("restore.type")}</p>
      <Field label={$texts.say("restore.key")} long bind:value={typed.key} problem={problems.key} {tried} />
      <Field label={$texts.say("restore.code")} long bind:value={typed.code} problem={problems.code} {tried} />
    </div>
  </div>
  <div class="buttons">
    <PlainButton label={$texts.say("app.next")} weight="primary" submits idle={file === null} busy={$sending !== null} />
    <a class="button ghost" href="/backups"><Icon name="chevron-left" /><span class="words">{$texts.say("app.back")}</span></a>
  </div>
</form>
