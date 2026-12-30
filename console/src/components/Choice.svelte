<script lang="ts">
  import { around } from "../page/context";

  /** An answer of a question, with its effect in one sentence and, when there is one, the mark of the recommended. */
  interface Props {
    name: string;
    title: string;
    hint?: string;
    checked: boolean;
    onchoose: (checked: boolean) => void;
    many?: boolean;
    recommended?: boolean;
  }
  const { name, title, hint = "", checked, onchoose, many = false, recommended = false }: Props = $props();
  const { texts } = around().console;
</script>

<label class="choice">
  <input type={many ? "checkbox" : "radio"} {name} {checked} onchange={(event) => onchoose(event.currentTarget.checked)} />
  <span class="words-of">
    <span class="strong">{title}</span>
    {#if hint !== ""}<span class="muted">{hint}</span>{/if}
    {#if recommended}<span class="badge">{$texts.say("app.recommended")}</span>{/if}
  </span>
</label>
