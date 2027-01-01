<script lang="ts">
  import { onDestroy } from "svelte";
  import { codePairs, keyGroups, readSheet } from "../logic/sheet";
  import { around } from "../page/context";
  import { SheetCamera, type CameraFailure } from "../page/sheet-code";
  import PlainButton from "./PlainButton.svelte";

  /**
   * Reads the code of the sheet with the camera (BKP-5.1): only when "Scan" is pressed, until the first
   * good reading. No picture leaves the page. Typing is always beside it.
   */
  interface Props {
    /** Told what was read, as the sheet shows it; the key is null in a sheet of the check code alone. */
    onread: (key: string | null, code: string) => void;
  }
  const { onread }: Props = $props();
  const { console } = around();
  const { texts } = console;
  let camera = $state.raw<SheetCamera | null>(null);
  let failure = $state<CameraFailure | null>(null);
  let has = $state<"nothing" | "code" | "all">("nothing");
  let alone: string | null = null;
  let hasKey = false;
  let video = $state<HTMLVideoElement>();

  function accept(text: string): boolean {
    const sheet = readSheet(text);
    if (sheet === null) return false;
    // The sheet of a new check code goes with the earlier one, that has the key: in whatever order they are
    // read, the key is of this and the code of that (BKP-2.6).
    if (sheet.key === null) alone = sheet.code;
    else hasKey = true;
    onread(sheet.key === null ? null : keyGroups(sheet.key), codePairs(alone ?? sheet.code));
    has = hasKey ? "all" : "code";
    camera = null;
    return true;
  }

  function stop(): void {
    camera?.stop();
    camera = null;
  }

  $effect(() => {
    const [opened, picture] = [camera, video];
    if (opened === null || picture === undefined) return;
    void opened.start(picture).then((why) => {
      if (why === null || camera !== opened) return;
      failure = why;
      camera = null;
    });
    return () => opened.stop();
  });
  onDestroy(stop);

  function scan(): void {
    [failure, has] = [null, "nothing"];
    camera = new SheetCamera(accept, () => console.seconds());
  }
</script>

<section class="stack-8">
  <h2>{$texts.say("restore.sheet")}</h2>
  <p class="muted">{$texts.say("restore.scan-hint")}</p>
  {#if camera !== null}
    <div class="camera arrives">
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={video} muted playsinline aria-label={$texts.say("restore.camera-picture")}></video>
    </div>
    <p class="small" role="status">{$texts.say("restore.scanning")} {$texts.say("restore.camera-hint")}</p>
    <div class="buttons"><PlainButton label={$texts.say("restore.camera-stop")} icon="x" onpress={stop} /></div>
  {:else}
    <div class="buttons"><PlainButton label={$texts.say("restore.scan")} icon="scan-line" done={has === "all" ? $texts.say("restore.scanned") : ""} onpress={scan} /></div>
    {#if failure !== null}<p class="small arrives" role="alert">{$texts.say(failure === "refused" ? "restore.camera-refused" : "restore.camera-absent")}</p>{/if}
    {#if has === "code"}<p class="small arrives" role="status">{$texts.say("restore.code-only-read")}</p>{/if}
  {/if}
</section>
