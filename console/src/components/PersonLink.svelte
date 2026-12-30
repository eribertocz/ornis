<script lang="ts">
  import type { PersonRow } from "../logic/people";
  import { initials } from "../logic/shown";
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";

  /** A person of the list. Its letters and its name go with it to its own page. */
  interface Props {
    person: PersonRow;
  }
  const { person }: Props = $props();
  const { texts } = around().console;
</script>

<a class="row" href={person.to}>
  <span class="avatar" style:view-transition-name="person-{person.key}" aria-hidden="true">{initials(person.name)}</span>
  <span class="words-of">
    <span class="strong">{person.name}{#if person.you}&nbsp;<span class="light">{$texts.say("people.you-mark")}</span>{/if}</span>
    <span class="small muted">{person.hint}</span>
  </span>
  <span class="go"><Icon name="chevron-right" /></span>
</a>
