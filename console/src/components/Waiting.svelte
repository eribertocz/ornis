<script lang="ts">
  import { around } from "../page/context";

  /** The place of what a page is loading. */
  const { texts } = around().console;
</script>

<p class="hidden" role="status">{$texts.say("app.loading")}</p>
<div class="waiting stack-16" aria-hidden="true">
  <div class="block tall"></div>
  <div class="split"><div class="block tall"></div><div class="block"></div></div>
</div>
