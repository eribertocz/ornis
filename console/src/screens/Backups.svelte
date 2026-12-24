<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Figures from "../components/Figures.svelte";
  import Loaded from "../components/Loaded.svelte";
  import NavigationRow from "../components/NavigationRow.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Shell from "../components/Shell.svelte";
  import StateMark from "../components/StateMark.svelte";
  import { backupsView, FIRST_BACKUPS } from "../logic/backups";
  import { around } from "../page/context";

  /** The backups: the last, the next, whether the weekly test passed, and those that are kept. */
  const { console } = around();
  const { texts } = console;
  let all = $state(false);
  let list = $state<HTMLElement>();

  function seeAll(): void {
    all = true;
    list?.focus();
  }
</script>

<Shell title={$texts.say("backups.title")} section={{ icon: "database-backup", key: "backups" }}>
  <Loaded name="getBackups">
    {#snippet children(backups, present)}
      {@const view = backupsView(backups, present, console.pages, $texts)}
      {#if view.empty !== null}
        <section class="nothing">
          <h2>{$texts.say("backups.empty")}</h2>
          <p class="muted">{view.empty}</p>
          <div class="buttons"><ActionButton action={view.now} /></div>
        </section>
      {:else}
        <section class="panel stack-16" aria-label={$texts.say("backups.title")}>
          <Figures figures={view.figures} />
          <div class="buttons">
            <ActionButton action={view.now} />
            {#if view.restore}<ActionButton action={view.restore} />{/if}
          </div>
        </section>
      {/if}
      <div class="split">
        {#if view.empty === null}
          <section class="stack-16">
            <h2 bind:this={list} tabindex="-1">{$texts.say("backups.kept")}</h2>
            <ul class="checks">
              {#each all ? view.kept : view.kept.slice(0, FIRST_BACKUPS) as backup, index (index)}
                <li class="check lined" data-state={backup.good ? "ok" : "bad"}>
                  <StateMark mark={backup.good ? "ok" : "bad"} />
                  <p class="strong words-of">{backup.when}</p>
                  <span class="end small muted">{backup.detail}</span>
                </li>
              {/each}
            </ul>
            {#if !all && view.kept.length > FIRST_BACKUPS}
              <div class="buttons"><PlainButton label={$texts.say("backups.see-rest", { count: view.kept.length - FIRST_BACKUPS })} onpress={seeAll} /></div>
            {/if}
          </section>
        {/if}
        {#if view.settings.length > 0}<section class="stack-16">
          <h2>{$texts.say("backups.settings")}</h2>
          <ul class="rows" class:half={view.empty !== null}>
            {#each view.settings as setting (setting.key)}
              <NavigationRow icon={setting.key === "folder" ? "folder" : "shield-check"} title={setting.title} hint={setting.hint} to={setting.to} />
            {/each}
          </ul>
        </section>{/if}
      </div>
    {/snippet}
  </Loaded>
</Shell>
