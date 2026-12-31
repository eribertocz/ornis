<script lang="ts" generics="Value extends string | number">
  import type { IconName } from "../../generated/icons";
  import Icon from "./Icon.svelte";
  import Tick from "./Tick.svelte";

  /** A few short answers in one line, of which one is chosen. */
  interface Props {
    legend: string;
    /** Whether the legend is only said, because what is around says it. */
    quiet?: boolean;
    options: readonly { readonly value: Value; readonly label: string; readonly icon?: IconName; readonly language?: string }[];
    value: Value;
    onchoose: (value: Value) => void;
  }
  const { legend, quiet = false, options, value, onchoose }: Props = $props();
  const name = $props.id();
</script>

<fieldset class="stack-8">
  <legend class={quiet ? "hidden" : "small"}>{legend}</legend>
  <div class="options">
    {#each options as option (option.value)}
      <label class="option" lang={option.language}>
        <input type="radio" {name} checked={option.value === value} onchange={() => onchoose(option.value)} />
        <span>{#if option.icon}<Icon name={option.icon} />{:else if option.value === value}<Tick />{/if}{option.label}</span>
      </label>
    {/each}
  </div>
</fieldset>
