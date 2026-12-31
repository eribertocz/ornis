<script lang="ts">
  import { onDestroy } from "svelte";
  import type { Invitation } from "../../generated/interface";
  import { lead } from "../logic/command";
  import type { InvitationView } from "../logic/invitation";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";
  import { copy } from "../page/hand";
  import ActionButton from "./ActionButton.svelte";
  import Arrival from "./Arrival.svelte";
  import Breakable from "./Breakable.svelte";
  import Fingerprint from "./Fingerprint.svelte";
  import PlainButton from "./PlainButton.svelte";
  import QrCode from "./QrCode.svelte";
  import Runs from "./Runs.svelte";
  import Segments from "./Segments.svelte";

  /**
   * How the link is handed over: to who is present, one code at a time so as not to confuse the camera;
   * to who is away, the whole invitation to copy. The code goes once it is used or ends.
   */
  interface Props {
    view: InvitationView;
    invitation: Invitation;
  }
  const { view, invitation }: Props = $props();
  const { console } = around();
  const { texts } = console;
  const EVERY = 3000;
  let way = $state<"here" | "away">("here");
  let prepared = $state(false);
  let copied = $state(false);
  const entering = $derived(prepared || view.guide === null);
  const ways = $derived([
    { value: "here", label: $texts.say("invitation.here"), icon: "smartphone" },
    { value: "away", label: $texts.say("invitation.away"), icon: "copy" },
  ] as const);
  // The page of a link has one link: another one is another page.
  // svelte-ignore state_referenced_locally
  const feed = console.feed("getLinkState", { path: { person: invitation.person } }, EVERY);
  const { known } = feed;
  onDestroy(() => feed.close());
  const link = $derived($known.status === "ready" ? $known.value.state : "waiting");

  async function copyLetter(): Promise<void> {
    copied = await copy(view.letter);
    if (!copied) console.tell($texts.say("address.copy-refused"));
  }
</script>

{#if link === "entered"}
  <Arrival here words={$texts.say("invitation.entered", { name: invitation.name })} />
  <div class="buttons"><ActionButton action={lead($texts.say("app.finished"), PATHS.people, "primary")} /></div>
{:else if link === "expired"}
  <p role="status">{$texts.say("invitation.expired")}</p>
  <div class="buttons"><ActionButton action={lead($texts.say("people.title"), PATHS.people, "primary")} /></div>
{:else}
  {#if view.mailed !== ""}<p>{view.mailed}</p>{/if}
  <div class="half"><Segments legend={$texts.say("invitation.way")} quiet options={ways} value={way} onchoose={(chosen) => (way = chosen)} /></div>
  {#key `${way} ${entering}`}
    {#if way === "away"}
      <div class="split side-first arrives">
        <article class="sheet">
          <p>{view.hello}</p>
          <ol class="numbers">
            {#if view.guide}
              <li><p class="strong">{$texts.say("invitation.set-up")}</p><p>{$texts.say("invitation.set-up-how")}</p><p class="strong"><Breakable text={view.guide.code.address} /></p></li>
              <li><p class="strong">{$texts.say("invitation.compare-when")}</p><Fingerprint groups={view.guide.fingerprint} /></li>
            {/if}
            <li><p class="strong">{$texts.say("invitation.create")}</p><p>{$texts.say("invitation.create-how")}</p><p class="strong"><Breakable text={view.link} /></p></li>
          </ol>
        </article>
        <div class="stack-16">
          <h2>{$texts.say("invitation.private")}</h2>
          <p>{$texts.say("invitation.private-why")}</p>
          <div class="buttons">
            <PlainButton label={$texts.say("invitation.copy")} icon="copy" weight="primary" done={copied ? $texts.say("app.copied") : ""} onpress={() => void copyLetter()} />
            <ActionButton action={lead($texts.say("app.finished"), PATHS.people, "ghost")} />
          </div>
        </div>
      </div>
    {:else if view.guide && !entering}
      <div class="split arrives">
        <div class="stack-16">
          <h2>{$texts.say("invitation.prepare")}</h2>
          <p><Runs runs={view.guide.how} /></p>
          <p class="strong">{$texts.say("invitation.compare")}</p>
          <Fingerprint groups={view.guide.fingerprint} />
        </div>
        <div class="stack-16">
          <QrCode code={view.guide.code} />
          <div class="buttons"><PlainButton label={$texts.say("invitation.prepared")} weight="primary" onpress={() => (prepared = true)} /></div>
        </div>
      </div>
    {:else}
      <div class="split arrives">
        <div class="stack-16">
          <h2>{$texts.say(view.guide ? "invitation.enter" : "invitation.enter-only")}</h2>
          <p>{$texts.say("invitation.enter-how")}</p>
          <Arrival here={false} words={$texts.say("invitation.waiting")} />
        </div>
        <div class="stack-16">
          <QrCode code={view.code} />
          <div class="buttons">
            <ActionButton action={lead($texts.say("app.finished"), PATHS.people, "primary")} />
            {#if view.guide}<PlainButton label={$texts.say("invitation.back")} weight="ghost" onpress={() => (prepared = false)} />{/if}
          </div>
        </div>
      </div>
    {/if}
  {/key}
{/if}
