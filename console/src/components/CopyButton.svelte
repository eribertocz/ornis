<script lang="ts">
  import { around } from "../page/context";
  import { copy } from "../page/hand";
  import type { Weight } from "../logic/command";
  import PlainButton from "./PlainButton.svelte";

  /** A button that copies a text, and says so for a moment; when the browser refuses, a word below the page says what to do. */
  interface Props {
    label: string;
    done: string;
    text: string;
    weight?: Weight;
  }
  const { label, done, text, weight = "plain" }: Props = $props();
  const { console } = around();
  const { texts } = console;
  let copied = $state(false);
  const WORD_STAYS = 2000;

  async function press(): Promise<void> {
    copied = await copy(text);
    if (!copied) console.tell($texts.say("address.copy-refused"));
    else setTimeout(() => (copied = false), WORD_STAYS);
  }
</script>

<PlainButton {label} {weight} icon="copy" done={copied ? done : ""} onpress={() => void press()} />
