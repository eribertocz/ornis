<script lang="ts">
  import type { SealSettings } from "../../generated/interface";
  import ActionButton from "../components/ActionButton.svelte";
  import Choice from "../components/Choice.svelte";
  import Facts from "../components/Facts.svelte";
  import FolderQuestion from "../components/FolderQuestion.svelte";
  import Loaded from "../components/Loaded.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Shell from "../components/Shell.svelte";
  import { sealChoices, sealCommand, sealFacts, sealFolders } from "../logic/backup-settings";
  import { lead } from "../logic/command";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** The outside copy of the seals (BKP-4), with its present state beside the choices. */
  const { console } = around();
  const { texts, sending } = console;
  type Where = SealSettings["choice"];
  let where = $state<Where | null>(null);
  let folder = $state<string | null>(null);
  let tried = $state(false);
  const isWhere = (value: string): value is Where => ["services", "folder", "off"].includes(value);
  const whereOf = (settings: SealSettings): Where => where ?? settings.choice;
  const folderOf = (settings: SealSettings): string => folder ?? settings.path ?? settings.folders[0]?.path ?? "";
  const isSame = (settings: SealSettings): boolean =>
    whereOf(settings) === settings.choice && (settings.choice !== "folder" || folderOf(settings) === settings.path);

  function save(event: SubmitEvent, settings: SealSettings): void {
    event.preventDefault();
    tried = true;
    const choice = whereOf(settings);
    const chosen = choice === "folder" ? folderOf(settings) : null;
    if (chosen !== "" && !isSame(settings)) void console.run(sealCommand({ choice, folder: chosen }, $texts));
  }
</script>

<Shell title={$texts.say("backups.seals")} lead={$texts.say("seals.lead")} back={{ title: $texts.say("backups.title"), to: PATHS.backups }}>
  <Loaded name="getSeals" every={null}>
    {#snippet children(settings, present)}
      <form novalidate class="stack-24" onsubmit={(event) => save(event, settings)}>
        <div class="split">
          <div class="stack-24">
            <fieldset class="stack-12">
              <legend>{$texts.say("seals.where")}</legend>
              {#each sealChoices($texts) as choice (choice.value)}
                <Choice name="where" title={choice.title} hint={choice.hint} recommended={choice.recommended ?? false} checked={whereOf(settings) === choice.value} onchoose={() => {
                  if (isWhere(choice.value)) where = choice.value;
                }} />
              {/each}
            </fieldset>
            {#if whereOf(settings) === "folder"}
              <div class="arrives">
                <FolderQuestion legend={$texts.say("folder.title")} choices={sealFolders(settings, $texts)} folder={folderOf(settings)} example={settings.folders[0]?.path ?? ""} {tried} onchoose={(chosen) => (folder = chosen)} />
              </div>
            {/if}
          </div>
          <section class="stack-16">
            <h2>{$texts.say("seals.state")}</h2>
            <Facts facts={sealFacts(settings, present, $texts)} />
          </section>
        </div>
        <div class="buttons">
          <PlainButton label={$texts.say("app.save-change")} weight="primary" submits idle={isSame(settings)} busy={$sending !== null} />
          <ActionButton action={lead($texts.say("app.cancel"), PATHS.backups, "ghost")} />
        </div>
      </form>
    {/snippet}
  </Loaded>
</Shell>
