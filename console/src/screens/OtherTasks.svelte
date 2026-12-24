<script lang="ts">
  import NavigationRow from "../components/NavigationRow.svelte";
  import Shell from "../components/Shell.svelte";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** The tasks seldom needed, each with its effect in one sentence. */
  const { console } = around();
  const { texts } = console;
</script>

<Shell title={$texts.say("other.title")} section={{ icon: "wrench", key: "other" }}>
  <ul class="rows half">
    <NavigationRow icon="file-text" title={$texts.say("other.report")} hint={$texts.say("other.report-hint")} to={PATHS.report} />
    <NavigationRow icon="key-round" title={$texts.say("other.keys")} hint={$texts.say("other.keys-hint")} to={PATHS.keys} />
    <NavigationRow icon="clock" title={$texts.say("other.pause")} hint={$texts.say("other.pause-hint")} to={PATHS.pause} />
    <NavigationRow icon="trash-2" title={$texts.say("other.uninstall")} hint={$texts.say("other.uninstall-hint")} onpress={() => void console.run({ do: "ask-uninstall" })} />
  </ul>
</Shell>
