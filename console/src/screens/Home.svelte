<script lang="ts">
  import { onDestroy } from "svelte";
  import { around } from "../page/context";
  import { homeView, rhythmOf } from "../logic/home";
  import HomeBody from "./HomeBody.svelte";
  import HomeWaiting from "./HomeWaiting.svelte";
  import Unloaded from "./Unloaded.svelte";

  /** The first screen (ADM-2.1). */
  const { console, now } = around();
  const { texts, changed } = console;
  const feed = console.feed("getInstallation", {}, rhythmOf);
  const { known } = feed;
  onDestroy(() => feed.close());

  let seen = changed.get();
  $effect(() => {
    if ($changed !== seen) void feed.refresh();
    seen = $changed;
  });
</script>

<svelte:head><title>{$texts.say("app.of-installation", { page: $texts.say("home.title") })}</title></svelte:head>

{#if $known.status === "ready"}
  {@const present = { clock: $known.value.clock, elapsed: Math.max(0, $now - $known.at) }}
  <HomeBody view={homeView($known.value, $known.lost, present, console.pages, $texts)} lost={$known.lost} onretry={() => void feed.refresh()} />
{:else if $known.status === "loading"}
  <HomeWaiting />
{:else}
  <Unloaded onretry={() => void feed.retry()} />
{/if}
