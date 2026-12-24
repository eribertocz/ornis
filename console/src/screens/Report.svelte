<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Shell from "../components/Shell.svelte";
  import { lead } from "../logic/command";
  import { PATHS } from "../logic/pages";
  import { shownLines } from "../logic/shown";
  import { around } from "../page/context";
  import { save } from "../page/hand";

  /** The diagnostic report, whole, before it is saved (ADM-2.4). */
  const { texts } = around().console;
  let saved = $state(false);

  function keep(name: string, report: string): void {
    save(name, report);
    saved = true;
  }
</script>

<Shell title={$texts.say("report.title")} lead={$texts.say("report.lead")} back={{ title: $texts.say("other.title"), to: PATHS.other }}>
  <Loaded name="getDiagnosticReport" every={null}>
    {#snippet children(answer)}
      {@const report = shownLines(answer.report)}
      <div class="split">
        <div class="stack-8">
          <h2 id="content">{$texts.say("report.content")}</h2>
          <!-- It scrolls, so the keyboard must reach it. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <pre class="report" tabindex="0" role="region" aria-labelledby="content">{report}</pre>
        </div>
        <div class="stack-16">
          <p class="muted">{$texts.say("report.holds")}</p>
          <div class="buttons">
            <PlainButton label={$texts.say("report.save")} icon="download" weight="primary" done={saved ? $texts.say("report.saved") : ""} onpress={() => keep(answer.name, report)} />
            <ActionButton action={lead($texts.say("app.cancel"), PATHS.other, "ghost")} />
          </div>
        </div>
      </div>
    {/snippet}
  </Loaded>
</Shell>
