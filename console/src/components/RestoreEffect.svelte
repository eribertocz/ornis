<script lang="ts">
  import type { CheckedFile } from "../../generated/interface";
  import { effectView } from "../logic/restore";
  import type { Present } from "../logic/time";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Facts from "./Facts.svelte";
  import PlainButton from "./PlainButton.svelte";
  import Told from "./Told.svelte";

  /** What is lost and what is not, the pause and the fresh sign-in, before anything begins (BKP-5.2, EXP-2.3). */
  interface Props {
    checked: CheckedFile;
    present: Present;
  }
  const { checked, present }: Props = $props();
  const { console } = around();
  const { texts } = console;
  const view = $derived(effectView(checked, present, $texts));
</script>

{#if view !== null}
  <div class="stack-24 half arrives">
    <Facts facts={view.facts} />
    <Told tone="warning" title={$texts.say("restore.after")} why={view.over ? $texts.say("restore.after-why") : ""}>
      <p>{view.pause}</p>
    </Told>
    <p class="small muted">{$texts.say("console.confirmation.sign-again")}</p>
    <div class="buttons">
      <ActionButton action={view.go} />
      <PlainButton label={$texts.say("app.back")} icon="chevron-left" weight="ghost" onpress={() => void console.run({ do: "give", order: "forgetBackupFile" })} />
    </div>
  </div>
{/if}
