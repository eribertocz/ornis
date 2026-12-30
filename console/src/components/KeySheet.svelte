<script lang="ts">
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";

  /**
   * The new recovery key, drawn as the sheet that it is (BKP-2.2). It starts covered; while one group is
   * asked, the others stay covered and only that gap is open.
   */
  interface Props {
    groups: readonly string[];
    organization: string;
    day: string;
    shown: boolean;
    /** The number of the group that is asked; null while the key is only shown. */
    asked?: number | null;
    typed?: string;
    problem?: string;
  }
  let { groups, organization, day, shown, asked = null, typed = $bindable(""), problem = "" }: Props = $props();
  const { texts } = around().console;
  const name = $props.id();
  const COVERED = "••••";
  let slot = $state<HTMLInputElement>();

  // The gap is the one thing to do on the page: who came to it types at once.
  $effect(() => slot?.focus());
</script>

<section class="sheet" aria-labelledby="{name}-title">
  <header class="between">
    <div><p class="brand" translate="no">Ornis</p><h2 id="{name}-title">{$texts.say("sheet.key")}</h2></div>
    <p class="small muted dated"><span>{organization}</span> <span>{day}</span></p>
  </header>
  <ol class="key" class:covered={!shown}>
    {#each groups as group, index (index)}
      <li class:asked={asked === index + 1}>
        <span class="label muted" aria-hidden={asked === index + 1}>{index + 1}</span>
        {#if asked === index + 1}
          <input
            bind:this={slot} class="slot" type="text" maxlength="8" bind:value={typed} autocomplete="off" autocapitalize="characters" spellcheck="false"
            aria-label={$texts.say("recovery-key.group", { number: asked })} aria-invalid={problem !== ""} aria-describedby="{name}-problem"
          />
        {:else}
          <span class="group">{shown ? group : COVERED}</span>
        {/if}
      </li>
    {/each}
  </ol>
  {#if asked !== null}<p class="field-problem small" id="{name}-problem" role="alert">{#if problem !== ""}<Icon name="circle-alert" size="small" /><span>{problem}</span>{/if}</p>{/if}
  <footer class="small muted">{asked === null ? $texts.say("recovery-key.opens") : $texts.say("recovery-key.missing", { number: asked })}</footer>
</section>
