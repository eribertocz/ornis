<script lang="ts">
  import type { NoticeView } from "../logic/notices";
  import { around } from "../page/context";
  import ActionButton from "./ActionButton.svelte";
  import Icon from "./Icon.svelte";
  import Runs from "./Runs.svelte";

  /** A lasting notice: what happens, one button for the exact step, and its closing (NTC-1). */
  interface Props {
    notice: NoticeView;
  }
  const { notice }: Props = $props();
  const { texts } = around().console;
</script>

<section class="message {notice.severe ? 'negative' : 'warning'}" aria-label={notice.title}>
  <Icon name={notice.severe ? "octagon-alert" : "triangle-alert"} />
  <div>
    {#if notice.severe}<p class="label word">{$texts.say("console.notice.severe")}</p>{/if}
    <h2 class="as-text">{notice.title}</h2>
    {#each notice.why as sentence, index (index)}<p>{sentence}</p>{/each}
    {#if notice.step !== ""}<p><Runs runs={$texts.runs("app.what-to-do-inline", { step: notice.step })} /></p>{/if}
    <div class="buttons">
      {#if notice.action}<ActionButton action={notice.action} />{/if}
      {#if notice.close}<ActionButton action={notice.close} />{/if}
    </div>
  </div>
</section>
