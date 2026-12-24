<script lang="ts">
  import type { Run } from "../logic/texts";
  import { lostCheck } from "../logic/task";
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";
  import PlainButton from "./PlainButton.svelte";
  import Runs from "./Runs.svelte";

  /** The connection was lost: what goes on meanwhile, and what to look at when it lasts. */
  interface Props {
    why?: string;
    check?: readonly Run[];
    onretry?: (() => void) | undefined;
  }
  const { why = "", check, onretry }: Props = $props();
  const { texts, entrance } = around().console;
  const network = $derived($entrance.status === "in" ? $entrance.session.network : null);
</script>

<div class="message warning" role="status">
  <Icon name="wifi-off" />
  <div>
    <h2>{$texts.say("lost.title")}</h2>
    <p>{why === "" ? $texts.say("lost.page") : why}</p>
    <p><Runs runs={check ?? lostCheck(network, $texts)} /></p>
    {#if onretry}<div class="buttons"><PlainButton label={$texts.say("app.retry-now")} onpress={onretry} /></div>{/if}
  </div>
</div>
