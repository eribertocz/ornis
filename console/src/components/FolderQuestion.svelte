<script lang="ts">
  import { untrack } from "svelte";
  import { OTHER, type ChoiceView } from "../logic/backup-settings";
  import { around } from "../page/context";
  import Choice from "./Choice.svelte";
  import Field from "./Field.svelte";

  /** A folder of the computer of Ornis: one of the disks that are there, or one that is typed. */
  interface Props {
    legend: string;
    choices: readonly ChoiceView[];
    /** The path that is chosen; what is typed, for another folder. */
    folder: string;
    onchoose: (folder: string) => void;
    example: string;
    tried: boolean;
  }
  const { legend, choices, folder, onchoose, example, tried }: Props = $props();
  const { texts } = around().console;
  let other = $state(false);
  let typed = $state("");

  $effect(() => {
    const path = other ? typed.trim() : null;
    untrack(() => {
      if (path !== null) onchoose(path);
    });
  });
</script>

<fieldset class="stack-12">
  <legend>{legend}</legend>
  {#each choices as choice (choice.value)}
    {@const isOther = choice.value === OTHER}
    <Choice name="folder" title={choice.title} hint={choice.hint} checked={isOther ? other : !other && folder === choice.value} onchoose={() => {
      other = isOther;
      if (!isOther) onchoose(choice.value);
    }} />
  {/each}
  {#if other}
    <div class="arrives">
      <Field label={$texts.say("folder.path")} hint={$texts.say("restore.other-folder-hint", { example })} bind:value={typed} problem={typed.trim() === "" ? $texts.say("folder.path-empty") : ""} {tried} />
    </div>
  {/if}
</fieldset>
