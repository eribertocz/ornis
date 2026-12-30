<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Facts from "../components/Facts.svelte";
  import Loaded from "../components/Loaded.svelte";
  import NavigationRow from "../components/NavigationRow.svelte";
  import PersonLink from "../components/PersonLink.svelte";
  import Shell from "../components/Shell.svelte";
  import { peopleView } from "../logic/people";
  import { rolesTable } from "../logic/roles";
  import { around } from "../page/context";
  import { fades, settles } from "../page/motion";

  /** The people by their role, and the invitations that wait (ACS-6.1). */
  const { console } = around();
  const { texts } = console;
</script>

<Shell title={$texts.say("people.title")} section={{ icon: "users", key: "people" }}>
  <Loaded name="getPeople">
    {#snippet children(people)}
      {@const view = peopleView(people, console.pages, $texts)}
      <div class="split">
        {#if view.alone}
          <section class="nothing">
            <h2>{$texts.say("people.only-you")}</h2>
            <p class="muted">{$texts.say("people.only-you-why")}</p>
            {#if view.invite}<div class="buttons"><ActionButton action={view.invite} icon="user-plus" /></div>{/if}
          </section>
        {:else}
          <div class="stack-24">
            {#if view.invite}<div class="buttons"><ActionButton action={view.invite} icon="user-plus" /></div>{/if}
            {#each view.groups as group (group.key)}
              <section class="stack-4" animate:settles>
                <h2 class="as-text small muted">{group.title}</h2>
                <ul class="rows">
                  {#each group.people as person (person.key)}<li animate:settles out:fades><PersonLink {person} /></li>{/each}
                </ul>
                {#if group.key === "administrator" && view.keep}<div class="buttons"><ActionButton action={view.keep} /></div>{/if}
              </section>
            {/each}
          </div>
        {/if}
        <div class="stack-24">
          {#if view.invitations.length > 0}
            <section class="stack-8">
              <h2>{$texts.say("people.pending")}</h2>
              <ul class="rows">
                {#each view.invitations as invitation (invitation.key)}
                  <NavigationRow icon="clock" title={invitation.name} hint={invitation.hint} to={invitation.to} />
                {/each}
              </ul>
            </section>
          {/if}
          <section class="stack-16">
            <h2>{$texts.say("people.roles")}</h2>
            <Facts facts={rolesTable($texts)} />
          </section>
        </div>
      </div>
    {/snippet}
  </Loaded>
</Shell>
