<script lang="ts">
  import type { BackupSettings } from "../../generated/interface";
  import ActionButton from "../components/ActionButton.svelte";
  import FolderQuestion from "../components/FolderQuestion.svelte";
  import Loaded from "../components/Loaded.svelte";
  import NavigationRow from "../components/NavigationRow.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Segments from "../components/Segments.svelte";
  import Shell from "../components/Shell.svelte";
  import { amounts, changeCommand, earlierFolders, folderChoices, isFewer, isSame, roomOf, type Chosen } from "../logic/backup-settings";
  import { lead } from "../logic/command";
  import { PATHS } from "../logic/pages";
  import { orderProblem } from "../logic/problem";
  import { around } from "../page/context";

  /** The folder of the backups and how many are kept (BKP-1.8), with the room that they need at once. */
  const { console } = around();
  const { texts, sending } = console;
  /** What the person changed here; the rest is what the installation says. */
  let changed = $state<Partial<Chosen>>({});
  let tried = $state(false);
  let counting = $state(false);
  const chosenOf = (settings: BackupSettings): Chosen => ({ folder: settings.in_use, ...settings.keep, ...changed });
  const asOptions = (numbers: readonly number[]) => numbers.map((value) => ({ value, label: String(value) }));

  async function save(event: SubmitEvent, settings: BackupSettings): Promise<void> {
    event.preventDefault();
    const chosen = chosenOf(settings);
    tried = true;
    if (chosen.folder === "" || isSame(settings, chosen) || counting) return;
    let deleted = 0;
    if (isFewer(settings, chosen)) {
      counting = true;
      const answer = await console.readOnce("countDeletedBackups", { query: { daily: String(chosen.daily), weekly: String(chosen.weekly) } });
      counting = false;
      // Nothing is asked without saying how many go (BKP-1.8).
      if (answer === null) {
        console.trouble.set(orderProblem({ kind: "problem", problem: null }, null, $texts));
        return;
      }
      deleted = answer.count;
    }
    await console.run(changeCommand(settings, chosen, deleted, $texts));
  }
</script>

<Shell title={$texts.say("backups.folder")} back={{ title: $texts.say("backups.title"), to: PATHS.backups }}>
  <Loaded name="getBackupSettings" every={null}>
    {#snippet children(settings)}
      {@const chosen = chosenOf(settings)}
      {@const { daily, weekly } = amounts(settings)}
      <form novalidate class="stack-24" onsubmit={(event) => void save(event, settings)}>
        <div class="split">
          <div class="stack-16">
            <FolderQuestion legend={$texts.say("folder.title")} choices={folderChoices(settings, $texts)} folder={chosen.folder} example={settings.in_use} {tried} onchoose={(folder) => (changed = { ...changed, folder: folder })} />
            {#each earlierFolders(settings, $texts) as words, index (index)}<p class="small muted">{words}</p>{/each}
          </div>
          <div class="stack-24">
            <h2>{$texts.say("keep.title")}</h2>
            <div class="stack-8">
              <Segments legend={$texts.say("keep.daily")} options={asOptions(daily)} value={chosen.daily} onchoose={(value) => (changed = { ...changed, daily: value })} />
              <p class="small muted">{$texts.say("keep.daily-hint")}</p>
            </div>
            <div class="stack-8">
              <Segments legend={$texts.say("keep.weekly")} options={asOptions(weekly)} value={chosen.weekly} onchoose={(value) => (changed = { ...changed, weekly: value })} />
              <p class="small muted">{$texts.say("keep.weekly-hint")}</p>
            </div>
            <p class="small muted" aria-live="polite">{roomOf(settings, chosen, $texts)}</p>
            <ul class="rows"><NavigationRow icon="scan-line" title={$texts.say("keep.code")} hint={$texts.say("keep.code-hint")} to={PATHS.checkCode} /></ul>
          </div>
        </div>
        <div class="buttons">
          <PlainButton label={$texts.say("app.save-changes")} weight="primary" submits idle={isSame(settings, chosen)} busy={counting || $sending !== null} />
          <ActionButton action={lead($texts.say("app.cancel"), PATHS.backups, "ghost")} />
        </div>
      </form>
    {/snippet}
  </Loaded>
</Shell>
