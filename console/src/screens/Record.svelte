<script lang="ts">
  import type { RecordEntry, RecordPage } from "../../generated/interface";
  import ActionButton from "../components/ActionButton.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Shell from "../components/Shell.svelte";
  import StateMark from "../components/StateMark.svelte";
  import { joinEntries, recordView } from "../logic/record";
  import { around } from "../page/context";

  /** Everything that changed, who and when (ADM-6). */
  const { console } = around();
  const { texts, entrance } = console;
  const administrator = $derived($entrance.status === "in" && $entrance.session.roles.includes("administrator"));
  let older = $state.raw<readonly RecordEntry[]>([]);
  let more = $state<boolean | null>(null);
  let busy = $state(false);

  async function loadMore(entries: readonly RecordEntry[]): Promise<void> {
    const last = entries.at(-1);
    if (last === undefined) return;
    busy = true;
    const page: RecordPage | null = await console.readOnce("getRecord", { query: { before: String(last.entry) } });
    busy = false;
    if (page === null) return;
    older = joinEntries(older, page.entries);
    more = page.more;
  }
</script>

<Shell title={$texts.say("record.title")} lead={$texts.say("record.lead")} section={{ icon: "scroll-text", key: "record" }}>
  <Loaded name="getRecord">
    {#snippet children(page)}
      {@const entries = joinEntries(page.entries, older)}
      {@const view = recordView(page, entries, $texts)}
      {#if view.altered}
        <div class="message negative" role="alert">
          <Icon name="octagon-alert" />
          <div>
            <p class="label word">{$texts.say("home.severe")}</p>
            <h2>{view.altered.title}</h2>
            <p>{view.altered.why}</p>
            {#if administrator}<div class="buttons"><ActionButton action={view.altered.action} /></div>{/if}
          </div>
        </div>
      {:else}
        <div class="settled small"><StateMark mark="ok" /><p>{view.complete}</p></div>
      {/if}
      {#each view.days as { day, entries: ofDay } (day)}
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
      {#if more ?? page.more}
        <div class="buttons"><PlainButton label={$texts.say("record.more")} {busy} onpress={() => void loadMore(entries)} /></div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
