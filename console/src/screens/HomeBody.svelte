<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Figures from "../components/Figures.svelte";
  import Icon from "../components/Icon.svelte";
  import LostMessage from "../components/LostMessage.svelte";
  import NavigationRow from "../components/NavigationRow.svelte";
  import NoticeMessage from "../components/NoticeMessage.svelte";
  import ProgressBar from "../components/ProgressBar.svelte";
  import Runs from "../components/Runs.svelte";
  import Tick from "../components/Tick.svelte";
  import Trouble from "../components/Trouble.svelte";
  import { lead } from "../logic/command";
  import type { HomeView } from "../logic/home";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** The first screen, drawn: the state leads, then what is done often, then the rest as a list. */
  interface Props {
    view: HomeView;
    lost?: boolean;
    onretry?: (() => void) | undefined;
  }
  const { view, lost = false, onretry }: Props = $props();
  const { texts } = around().console;
  const icons = { address: "globe", services: "activity", record: "scroll-text", versions: "package", other: "wrench" } as const;
</script>

<main class="home">
  <section class="band">
    <div class="wrap">
      <div class="state-of">
        <span class="seal {view.state}" aria-hidden="true">
          {#if view.state === "ok"}<Tick />{:else}<Icon name={view.state === "bad" ? "octagon-alert" : "triangle-alert"} />{/if}
        </span>
        <div class="stack-4">
          <h1 tabindex="-1" class="figure">{view.title}</h1>
          <p class="muted">{view.lead}</p>
        </div>
      </div>
      {#if view.head}
        <div class="remedy">
          {#each view.head.why as sentence (sentence)}<p>{sentence}</p>{/each}
          {#if view.head.step !== ""}<p><Runs runs={$texts.runs("app.what-to-do-inline", { step: view.head.step })} /></p>{/if}
          {#if view.head.action}<div class="buttons"><ActionButton action={view.head.action} /></div>{/if}
        </div>
      {:else if view.solve}
        <div class="buttons"><ActionButton action={view.solve} /></div>
      {/if}
      <Figures figures={view.figures} />
    </div>
  </section>
  <div class="wrap messages">
    {#if lost}<LostMessage {onretry} />{/if}
    <Trouble />
    {#if view.running}
      <section class="panel stack-8" aria-label={view.running.title}>
        <p class="between"><span class="title-2">{view.running.title}</span><span class="muted">{view.running.progress.left}</span></p>
        <ProgressBar progress={view.running.progress} />
        <div class="between">
          <span class="small muted">{view.running.progress.step}</span>
          <ActionButton action={lead($texts.say("home.see-task"), view.running.to)} />
        </div>
      </section>
    {/if}
    {#each view.notices as notice (notice.key)}<NoticeMessage {notice} />{/each}
  </div>
  <div class="wrap tasks">
    <section class="cards" aria-label={$texts.say("home.frequent")}>
      <div class="card">
        <a class="row" href={PATHS.backups}>
          <span class="tile" data-share="backups-icon"><Icon name="database-backup" size="large" /></span>
          <span class="words-of">
            <span class="title-2"><span data-share="backups-title">{$texts.say("backups.title")}</span></span>
            <span class="small muted">{view.backups.hint}</span>
          </span>
          <span class="go"><Icon name="chevron-right" /></span>
        </a>
        <div><ActionButton action={view.backups.action} /></div>
      </div>
      {#if view.people}<div class="card">
        <a class="row" href={view.people.to}>
          <span class="tile"><Icon name="users" size="large" /></span>
          <span class="words-of">
            <span class="title-2">{$texts.say("people.title")}</span>
            <span class="small muted">{$texts.say("home.people-hint")}</span>
          </span>
          <span class="go"><Icon name="chevron-right" /></span>
        </a>
        {#if view.people.action}<div><ActionButton action={view.people.action} /></div>{/if}
      </div>{/if}
    </section>
    <nav aria-label={$texts.say("home.more")}>
      <ul class="rows">
        {#each view.entries as entry (entry.key)}
          <NavigationRow icon={icons[entry.key]} title={entry.title} hint={entry.hint} to={entry.to} share={entry.key} />
        {/each}
      </ul>
    </nav>
  </div>
</main>
