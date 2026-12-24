<script lang="ts">
  import PlainButton from "../components/PlainButton.svelte";
  import ProblemMessage from "../components/ProblemMessage.svelte";
  import { problemView } from "../logic/problem";
  import { around } from "../page/context";

  /** A page that could not be drawn: an answer that nobody foresaw never leaves it empty (EXP-4.1). */
  interface Props {
    onretry: () => void;
  }
  const { onretry }: Props = $props();
  const { texts } = around().console;
</script>

<main class="page narrow">
  <h1 tabindex="-1">{$texts.say("home.title")}</h1>
  <ProblemMessage problem={problemView(null, null, $texts)}>
    {#snippet more()}<PlainButton label={$texts.say("app.retry")} weight="primary" onpress={onretry} />{/snippet}
  </ProblemMessage>
</main>
