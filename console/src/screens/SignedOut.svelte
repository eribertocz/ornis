<script lang="ts">
  import PlainButton from "../components/PlainButton.svelte";
  import Still from "../components/Still.svelte";
  import { around } from "../page/context";

  /** The session ended, and why. */
  interface Props {
    reason: "unused" | "ended" | "absent" | "left";
  }
  const { reason }: Props = $props();
  const { console } = around();
  const { texts } = console;
</script>

<Still title={$texts.say("ended.title")}>
  {#if reason === "unused"}<p>{$texts.say("ended.unused")}</p>{:else if reason === "ended"}<p>{$texts.say("console.session.ended-hours")}</p>{/if}
  <div class="buttons"><PlainButton label={$texts.say("ended.again")} icon="log-in" weight="primary" onpress={() => console.signIn()} /></div>
</Still>
