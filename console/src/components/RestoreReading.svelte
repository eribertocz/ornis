<script lang="ts">
  import type { CheckedFile } from "../../generated/interface";
  import { around } from "../page/context";
  import Breakable from "./Breakable.svelte";
  import PlainButton from "./PlainButton.svelte";
  import ProgressBar from "./ProgressBar.svelte";

  /** The whole file is read before anything changes: how far it is, and the way to stop. */
  interface Props {
    checked: CheckedFile;
  }
  const { checked }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;
  const progress = $derived({ part: checked.part / 100, label: $texts.say("restore.reading"), step: "", left: "" });
</script>

<section class="stack-16 half arrives">
  <p class="strong"><Breakable text={checked.file.file} /></p>
  <ProgressBar {progress} />
  <div class="buttons"><PlainButton label={$texts.say("app.cancel")} busy={$sending !== null} onpress={() => void console.run({ do: "give", order: "forgetBackupFile" })} /></div>
</section>
