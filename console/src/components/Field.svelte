<script lang="ts">
  import Icon from "./Icon.svelte";
  import Tick from "./Tick.svelte";

  /**
   * A free text with its label. What is wrong is said once the person leaves it or tries to go on, and
   * goes as soon as it is right. Nothing typed is offered again by the browser, nor sent to a corrector.
   */
  interface Props {
    label: string;
    value: string;
    hint?: string;
    /** What is wrong with the value; empty when it is right. */
    problem?: string;
    /** Whether the person tried to go on: then it is said at once. */
    tried?: boolean;
    long?: boolean;
  }
  let { label, value = $bindable(), hint = "", problem = "", tried = false, long = false }: Props = $props();
  const name = $props.id();
  let left = $state(false);
  const wrong = $derived(problem !== "" && (tried || (left && value !== "")));
  const right = $derived(problem === "" && value !== "");
  const described = $derived([hint === "" ? "" : `${name}-hint`, wrong ? `${name}-problem` : ""].join(" ").trim() || undefined);
</script>

<div class="field-row">
  <label for={name}>{label}</label>
  {#if hint !== ""}<p class="small muted" id="{name}-hint">{hint}</p>{/if}
  <div class="control">
    {#if long}
      <textarea id={name} class="field" rows="4" bind:value onblur={() => (left = true)} aria-invalid={wrong} aria-describedby={described} autocomplete="off" autocapitalize="off" spellcheck="false"></textarea>
    {:else}
      <input id={name} class="field" type="text" bind:value onblur={() => (left = true)} aria-invalid={wrong} aria-describedby={described} autocomplete="off" autocapitalize="off" spellcheck="false" />
    {/if}
    {#if right}<span class="valid"><Tick /></span>{/if}
  </div>
  <p class="field-problem" id="{name}-problem" role="alert">{#if wrong}<Icon name="circle-alert" size="small" /><span>{problem}</span>{/if}</p>
</div>
