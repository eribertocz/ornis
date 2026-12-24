<script lang="ts">
  import type { Session } from "../../generated/interface";
  import Runs from "../components/Runs.svelte";
  import Still from "../components/Still.svelte";
  import { around } from "../page/context";

  /** The page of who is not an administrator (ADM-1.1). */
  interface Props {
    session: Session;
  }
  const { session }: Props = $props();
  const { texts } = around().console;
</script>

<Still title={$texts.say("refused.title")}>
  <p><Runs runs={$texts.runs("refused.why", { name: session.name })} /></p>
  <div class="buttons"><a class="button primary" href={session.dashboards}><span class="words">{$texts.say("refused.dashboards")}</span></a></div>
</Still>
