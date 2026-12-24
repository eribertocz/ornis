<script lang="ts">
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";

  /** A short word below the page. Its region is always there, so that a screen reader says it. */
  const { console } = around();
  const { texts, toast } = console;
</script>

<div class="toast" class:empty={$toast === null}>
  <p role="status">{$toast?.text ?? ""}</p>
  {#if $toast}
    <div class="buttons">
      {#if $toast.undo}
        <button type="button" class="button plain" onclick={() => $toast?.undo?.()}>
          <Icon name="undo-2" /><span class="words">{$texts.say("app.undo")}</span>
        </button>
      {/if}
      <button type="button" class="button ghost only-icon" aria-label={$texts.say("console.notice.close")} onclick={() => console.hush()}>
        <Icon name="x" />
      </button>
    </div>
  {/if}
</div>
