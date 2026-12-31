<script lang="ts">
  import { qrPath } from "../logic/qr";
  import { sheetText } from "../logic/sheet";
  import { around } from "../page/context";
  import { codeRows } from "../page/sheet-code";
  import Fingerprint from "./Fingerprint.svelte";
  import PlainButton from "./PlainButton.svelte";
  import Runs from "./Runs.svelte";
  import Steps from "./Steps.svelte";

  /**
   * The sheet as it is printed (BKP-2.3): with the recovery key, or only with a new check code. The page
   * draws its code by itself, and nothing of it is in an address.
   */
  interface Props {
    groups: readonly string[] | null;
    fingerprint: string;
    pairs: readonly string[];
    organization: string;
    day: string;
    onback: () => void;
  }
  const { groups, fingerprint, pairs, organization, day, onback }: Props = $props();
  const { texts } = around().console;
  const code = $derived(qrPath(codeRows(sheetText(groups === null ? null : groups.join(""), fingerprint))));
  const whole = $derived(groups !== null);
</script>

<div class="paper-page stack-24">
  <div class="buttons paper-bar">
    <PlainButton label={$texts.say("app.go-back")} icon="chevron-left" weight="ghost" onpress={onback} />
    <PlainButton label={$texts.say("app.print")} icon="printer" weight="primary" onpress={() => print()} />
  </div>
  <article class="paper" data-theme="light">
    <header>
      <div class="stack-4">
        <p class="brand" translate="no">Ornis</p>
        <h2 class="as-title">{$texts.say(whole ? "sheet.title" : "sheet.code-title")}</h2>
        <p>{organization} · {day}</p>
      </div>
      <div class="qr" role="img" aria-label={$texts.say(whole ? "sheet.qr" : "sheet.code-qr")}>
        <svg viewBox={code.box} shape-rendering="crispEdges" aria-hidden="true"><path d={code.path} /></svg>
      </div>
    </header>
    <p><Runs runs={$texts.runs(whole ? "sheet.keep" : "sheet.code-keep")} /></p>
    {#if groups !== null}
      <section class="stack-8">
        <h3>1. {$texts.say("sheet.key")}</h3>
        <p class="small">{$texts.say("sheet.key-why")}</p>
        <ol class="key">{#each groups as group, index (index)}<li><span class="label muted">{index + 1}</span><span class="group">{group}</span></li>{/each}</ol>
      </section>
    {/if}
    <section class="stack-8">
      <h3>2. {$texts.say("sheet.code-part")}</h3>
      <p class="small">{$texts.say("sheet.code-why")}</p>
      <Fingerprint groups={pairs} />
    </section>
    {#if whole}
      <section class="stack-8">
        <h3>{$texts.say("sheet.use")}</h3>
        <Steps steps={[$texts.runs("sheet.use-1"), $texts.runs("sheet.use-2"), $texts.runs("sheet.use-3")]} />
      </section>
    {/if}
  </article>
</div>
