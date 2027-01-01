<script lang="ts">
  import type { Restore, RestoreFile } from "../../generated/interface";
  import ActionButton from "../components/ActionButton.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Rail from "../components/Rail.svelte";
  import RestoreEffect from "../components/RestoreEffect.svelte";
  import RestoreForm from "../components/RestoreForm.svelte";
  import RestoreReading from "../components/RestoreReading.svelte";
  import RestoreUndo from "../components/RestoreUndo.svelte";
  import Shell from "../components/Shell.svelte";
  import Told from "../components/Told.svelte";
  import { lead } from "../logic/command";
  import { PATHS, taskPath } from "../logic/pages";
  import { around } from "../page/context";

  /**
   * A restore until it begins (BKP-5): the file and its sheet, the reading of the whole file, and the effect.
   * Its task has a page of its own. What was typed is only in the memory of this page and of `ornis`.
   */
  const { console } = around();
  const { texts } = console;
  let typed = $state({ key: "", code: "" });
  let chosen = $state.raw<RestoreFile | null | undefined>(undefined);
  let step = $state<"file" | "reading" | "effect">("file");
  const titles = { file: "restore.title", reading: "restore.reading", effect: "restore.effect" } as const;
  const leads = { file: "restore.lead", reading: "restore.reading-hint", effect: "" } as const;
  const words = $derived(leads[step]);
  /** Often while the file is read, and as any page otherwise. */
  const rhythm = ({ checked }: Restore): number => (checked?.state === "reading" ? 1000 : 30_000);

  function look({ checked }: Restore): void {
    const states = { reading: "reading", ready: "effect", refused: "file" } as const;
    step = checked === null ? "file" : states[checked.state];
  }
</script>

<Shell title={$texts.say(titles[step])} lead={words === "" ? "" : $texts.say(words)} back={{ title: $texts.say("backups.title"), to: PATHS.backups }}>
  <Rail now={step === "effect" ? "confirm" : "file"} />
  <Loaded name="getRestore" every={rhythm} ontold={look}>
    {#snippet children(restore, present)}
      {@const running = restore.task}
      {#if running !== null}
        <Told tone="warning" title={$texts.say("restore.title.running")}>
          <div class="buttons"><ActionButton action={lead($texts.say("home.see-task"), taskPath(running), "primary")} /></div>
        </Told>
      {:else if restore.checked?.state === "reading"}
        <RestoreReading checked={restore.checked} />
      {:else if restore.checked?.state === "ready"}
        <RestoreEffect checked={restore.checked} {present} />
      {:else}
        <Loaded name="getRestoreFiles" every={null}>
          {#snippet children(files)}
            <RestoreForm {files} bind:typed {chosen} checked={restore.checked} onchoose={(file) => (chosen = file)} />
          {/snippet}
        </Loaded>
        {#if restore.undo}<RestoreUndo undo={restore.undo} unreadable={restore.unreadable} {present} />{/if}
      {/if}
    {/snippet}
  </Loaded>
</Shell>
