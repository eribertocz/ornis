<script lang="ts" generics="Name extends PageRead">
  import { onDestroy, type Snippet } from "svelte";
  import type { AnswerOf, Details, PageRead } from "../client/client";
  import type { Rhythm } from "../client/feed";
  import type { Present } from "../logic/time";
  import { around } from "../page/context";
  import LostMessage from "./LostMessage.svelte";
  import PlainButton from "./PlainButton.svelte";
  import ProblemMessage from "./ProblemMessage.svelte";
  import Waiting from "./Waiting.svelte";
  import { unloadedView } from "../logic/unloaded";

  /** What a page reads: while it loads, when it fails, and kept in sight when the connection is lost. */
  interface Props {
    name: Name;
    /** What of it is read. */
    details?: Details;
    /** The milliseconds between two reads, or what decides them; null reads once. */
    every?: Rhythm<AnswerOf<Name>>;
    /** Told each time that what the page knows changes, for words outside of it. */
    ontold?: (value: AnswerOf<Name>, present: Present) => void;
    children: Snippet<[AnswerOf<Name>, Present]>;
  }
  const { name, details = {}, every, ontold, children }: Props = $props();
  const { console, now } = around();
  const { texts, changed } = console;
  // A page reads one thing while it is open.
  // svelte-ignore state_referenced_locally
  const feed = console.feed(name, details, every);
  const { known } = feed;
  onDestroy(() => feed.close());

  $effect(() => {
    if ($known.status === "ready") ontold?.($known.value, { clock: $known.value.clock, elapsed: Math.max(0, $now - $known.at) });
  });

  let seen = changed.get();
  $effect(() => {
    if ($changed !== seen) void feed.refresh();
    seen = $changed;
  });
</script>

{#if $known.status === "ready"}
  {#if $known.lost}<LostMessage onretry={() => void feed.refresh()} />{/if}
  {@render children($known.value, { clock: $known.value.clock, elapsed: Math.max(0, $now - $known.at) })}
{:else if $known.status === "loading"}
  <Waiting />
{:else}
  <ProblemMessage problem={unloadedView($texts)}>
    {#snippet more()}<PlainButton label={$texts.say("app.retry")} weight="primary" onpress={() => void feed.retry()} />{/snippet}
  </ProblemMessage>
{/if}
