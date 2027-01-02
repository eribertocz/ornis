<script lang="ts">
  import type { RestoreFile, RestoreFiles } from "../../generated/interface";
  import { folderName } from "../logic/backups";
  import { copiesFolder, fileView, latest, offered } from "../logic/restore";
  import { around } from "../page/context";
  import Breakable from "./Breakable.svelte";
  import Choice from "./Choice.svelte";
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";
  import PlainButton from "./PlainButton.svelte";

  /**
   * Which file: the latest one is chosen, and the others and another folder are one press away. The file
   * is on the computer of Ornis, so its folder is typed as that computer names it.
   */
  interface Props {
    files: RestoreFiles;
    chosen: RestoreFile | null;
    onchoose: (file: RestoreFile | null) => void;
  }
  const { files, chosen, onchoose }: Props = $props();
  const { console } = around();
  const { texts } = console;
  let open = $state(false);
  let typed = $state("");
  let tried = $state(false);
  let looking = $state(false);
  /** The files of the folder that was typed; null while it is that of the backups. */
  let other = $state.raw<RestoreFiles | null>(null);
  const seen = $derived(other ?? files);
  const zone = $derived(files.clock.zone);
  const shownFile = $derived(chosen === null ? null : fileView(chosen, zone, $texts));

  async function look(): Promise<void> {
    tried = true;
    if (typed.trim() === "" || looking) return;
    looking = true;
    const answer = await console.readOnce("getRestoreFiles", { query: { folder: typed.trim() } });
    looking = false;
    other = answer ?? { ...files, path: typed.trim(), folder: { label: null, place: typed.trim() }, files: [] };
    onchoose(latest(other.files));
  }
</script>

<section class="stack-16">
  <h2>{$texts.say("restore.file")}</h2>
  {#if shownFile !== null && !open}
    <div class="file arrives">
      <span class="muted"><Icon name="file-text" /></span>
      <div class="words-of"><p class="strong"><Breakable text={shownFile.file} /></p><p class="small muted">{shownFile.detail}</p></div>
    </div>
    <div class="buttons"><PlainButton label={$texts.say("restore.file-other")} icon="folder-open" onpress={() => (open = true)} /></div>
  {:else}
    <fieldset class="stack-24 arrives">
      <legend class="hidden">{$texts.say("restore.file")}</legend>
      {#each offered(seen.files) as group (group[0]?.kind)}
        <div class="stack-12">
          {#each group as file (`${file.folder}/${file.file}`)}
            {@const view = fileView(file, zone, $texts)}
            <Choice name="file" title={view.file} hint={view.detail} checked={chosen?.file === file.file && chosen.folder === file.folder} onchoose={() => onchoose(file)} />
          {/each}
        </div>
      {/each}
      {#if seen.files.length === 0}
        <div class="stack-8" role="status">
          <p>{other === null ? $texts.say("restore.none-kept") : $texts.say("restore.none-in-folder", { folder: folderName(seen.folder, $texts) })}</p>
          {#if other !== null}<p class="muted measure">{$texts.say("restore.none-in-folder-hint", { example: copiesFolder(files.path) })}</p>{/if}
        </div>
      {/if}
    </fieldset>
    <div class="stack-8">
      <Field label={$texts.say("restore.other-folder")} hint={$texts.say("restore.other-folder-hint", { example: files.path })} bind:value={typed} problem={typed.trim() === "" ? $texts.say("folder.path-empty") : ""} {tried} />
      <div class="buttons"><PlainButton label={$texts.say("restore.look-in-folder")} icon="folder-open" busy={looking} onpress={() => void look()} /></div>
    </div>
  {/if}
</section>
