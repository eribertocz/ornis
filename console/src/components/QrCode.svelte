<script lang="ts">
  import type { GuideCode } from "../logic/address";
  import { qrPath } from "../logic/qr";
  import { around } from "../page/context";
  import Breakable from "./Breakable.svelte";

  /** A code for the camera, and its address in letters for who has none, unless it is a secret. */
  interface Props {
    code: GuideCode;
  }
  const { code }: Props = $props();
  const { texts } = around().console;
  const drawn = $derived(qrPath(code.rows));
</script>

<div class="stack-8">
  <!-- Always dark on light, in every theme: some cameras do not read the opposite. -->
  <div class="qr" data-theme="light" role="img" aria-label={code.label}>
    <svg viewBox={drawn.box} shape-rendering="crispEdges" aria-hidden="true"><path d={drawn.path} /></svg>
  </div>
  {#if code.address !== ""}<p class="small">
    <span class="muted">{$texts.say("devices.no-camera")}</span><br />
    <span class="strong"><Breakable text={code.address} /></span>
  </p>{/if}
</div>
