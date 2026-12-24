<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Shell from "../components/Shell.svelte";
  import { lead } from "../logic/command";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** An address that the console does not have, with its way back. */
  const { texts } = around().console;
</script>

<Shell title={$texts.say("console.missing-page.title")} lead={$texts.say("console.missing-page.why")} narrow>
  <div class="buttons"><ActionButton action={lead($texts.say("console.missing-page.go"), PATHS.home, "primary")} /></div>
</Shell>
