<script lang="ts">
  import PlainButton from "../components/PlainButton.svelte";
  import ProblemMessage from "../components/ProblemMessage.svelte";
  import { unloadedView } from "../logic/unloaded";
  import { around } from "../page/context";

  /** The console could not read the installation. It keeps trying by itself. */
  interface Props {
    onretry: () => void;
  }
  const { onretry }: Props = $props();
  const { texts } = around().console;
</script>

<main class="page narrow">
  <h1 tabindex="-1">{$texts.say("home.title")}</h1>
  <ProblemMessage problem={unloadedView($texts)}>
    {#snippet more()}<PlainButton label={$texts.say("app.retry")} weight="primary" onpress={onretry} />{/snippet}
  </ProblemMessage>
</main>
