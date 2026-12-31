<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Loaded from "../components/Loaded.svelte";
  import PersonBody from "../components/PersonBody.svelte";
  import Shell from "../components/Shell.svelte";
  import { PATHS } from "../logic/pages";
  import { pendingView, personView } from "../logic/people";
  import { initials } from "../logic/shown";
  import { around } from "../page/context";

  /** A person: its role, its devices and its access, or the invitation that it did not use yet. */
  interface Props {
    person: string;
  }
  const { person }: Props = $props();
  const { texts } = around().console;
  let head = $state({ name: "", lead: "" });
</script>

<Shell title={head.name || $texts.say("people.title")} lead={head.lead} back={{ title: $texts.say("people.title"), to: PATHS.people }}>
  {#snippet face()}
    {#if head.name !== ""}<span class="avatar big" style:view-transition-name="person-{person}" aria-hidden="true">{initials(head.name)}</span>{/if}
  {/snippet}
  <Loaded name="getPeople" ontold={({ people, invitations }) => {
    const [found, invited] = [people.find((one) => one.person === person), invitations.find((one) => one.person === person)];
    if (found) head = personView(found, $texts);
    else if (invited) head = pendingView(invited, $texts);
  }}>
    {#snippet children({ people, invitations })}
      {@const found = people.find((one) => one.person === person)}
      {@const invited = invitations.find((one) => one.person === person)}
      {#if found}
        <PersonBody person={found} />
      {:else if invited}
        {@const view = pendingView(invited, $texts)}
        <p class="measure">{$texts.say("pending.why")}</p>
        <div class="buttons"><ActionButton action={view.again} /><ActionButton action={view.cancel} /></div>
      {:else}
        <div class="nothing">
          <h2>{$texts.say("console.missing-page.title")}</h2>
          <p class="muted">{$texts.say("console.missing-page.why")}</p>
          <div class="buttons"><a class="button" href={PATHS.people}>{$texts.say("people.title")}</a></div>
        </div>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
