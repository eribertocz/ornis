<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Names } from "../../generated/interface";
  import { lead as leadTo } from "../logic/command";
  import { hasArrived, shown, wayBack } from "../logic/names";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Arrival from "./Arrival.svelte";
  import Loaded from "./Loaded.svelte";
  import Shell from "./Shell.svelte";
  import Told from "./Told.svelte";

  /**
   * A page of the assistant of names (NET-2.6). While it is open it waits for a device, and when one arrives
   * what comes next takes the place of the steps.
   */
  interface Props {
    title: string;
    lead: string;
    /** Whether its steps have the address of the computer, which `ornis` keeps then. */
    steps?: boolean;
    children: Snippet<[Names]>;
  }
  const { title, lead, steps = false, children: body }: Props = $props();
  const { console } = around();
  const { texts } = console;
  const EVERY = 5000;
  /** Once a device arrived the page goes on with it, whatever a later answer says. */
  let arrived = $state(false);
  /** The address that `ornis` knows that this page showed, or that is on its way. */
  let told = "";
  /** The last answer that was looked at: the page is told of it again each second. */
  let seen: Names | null = null;
  /** How many times the address was not kept. Orders count as use, so a page that nobody uses stops giving them. */
  let failures = 0;
  const MOST_FAILURES = 3;
  const back = $derived(steps ? { title: $texts.say("names.back"), to: PATHS.names } : wayBack(console.cameFrom, $texts));
  const away = $derived($texts.sentences("notice.no-address"));

  async function keep(names: Names): Promise<void> {
    if (names === seen) return;
    seen = names;
    const { clock, address } = names;
    if (console.helpedSince === "") console.helpedSince = clock.now;
    arrived ||= hasArrived(names, console.helpedSince);
    if (!steps || address === null || address === told || failures === MOST_FAILURES) return;
    told = address;
    const outcome = await console.carry(shown(address));
    if (outcome.kind === "done") {
      failures = 0;
      return;
    }
    // The next answer tries again.
    failures += 1;
    told = "";
  }
</script>

<Shell title={arrived ? $texts.say("names.title") : title} lead={arrived ? "" : lead} {back}>
  <Loaded name="getNames" every={EVERY} ontold={(names) => void keep(names)}>
    {#snippet children(names)}
      {#if arrived}
        <div class="stack-24 half arrives">
          <Arrival here words={$texts.say("devices.arrived")} />
          <p>{$texts.say("names.arrived")}</p>
          <div class="buttons">
            <ActionButton action={leadTo($texts.say("devices.install"), PATHS.guide, "primary")} />
            <ActionButton action={leadTo($texts.say("names.has-it"), PATHS.address)} />
          </div>
        </div>
      {:else if steps && names.address === null}
        <Told tone="warning" title={(away[0] ?? "").replace(/\.$/, "")} why={away.slice(1).join(" ")} />
      {:else}
        {@render body(names)}
      {/if}
    {/snippet}
  </Loaded>
</Shell>
