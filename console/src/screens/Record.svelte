<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Shell from "../components/Shell.svelte";
  import StateMark from "../components/StateMark.svelte";
  import { administers } from "../logic/console";
  import { recordView } from "../logic/record";
  import { RecordLog } from "../logic/record-log";
  import { around } from "../page/context";

  /** Everything that changed, who and when (ADM-6). */
  const { console } = around();
  const { texts, entrance } = console;
  const log = new RecordLog((entry) => console.readOnce("getRecord", { query: { before: String(entry) } }));
  const { state: read } = log;
</script>

<Shell title={$texts.say("record.title")} lead={$texts.say("record.lead")} section={{ icon: "scroll-text", key: "record" }}>
  <Loaded name="getRecord" ontold={(page) => log.learn(page)}>
    {#snippet children(page)}
      {@const view = recordView(page, $read.entries, $texts)}
      {#if view.altered}
        <div class="message negative" role="alert">
          <Icon name="octagon-alert" />
          <div>
            <p class="label word">{$texts.say("console.notice.severe")}</p>
            <h2>{view.altered.title}</h2>
            <p>{view.altered.why}</p>
            {#if administers($entrance)}<div class="buttons"><ActionButton action={view.altered.action} /></div>{/if}
          </div>
        </div>
      {:else}
        <div class="settled small"><StateMark mark="ok" /><p>{view.complete}</p></div>
      {/if}
      {#each view.days as { key, day, entries: ofDay } (key)}
        <section class="day">
          <h2>{day}</h2>
          <ul class="entries">
            {#each ofDay as entry (entry.key)}
              <li>
                <span class="muted"><Icon name={entry.icon} /></span>
                <div class="words-of"><p class="strong">{entry.what}</p><p class="small muted">{entry.who}</p></div>
                <span class="end small muted">{entry.when}</span>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
      {#if $read.failed}<p role="alert">{$texts.say("console.record.more-failed")}</p>{/if}
      {#if $read.more}
        <div class="buttons"><PlainButton label={$texts.say("record.more")} busy={$read.busy} onpress={() => void log.loadMore()} /></div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
