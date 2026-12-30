<script lang="ts">
  import type { Invitation } from "../../generated/interface";
  import ActionButton from "../components/ActionButton.svelte";
  import InvitationBody from "../components/InvitationBody.svelte";
  import Shell from "../components/Shell.svelte";
  import { command, lead } from "../logic/command";
  import { invitationView } from "../logic/invitation";
  import { PATHS, personPath } from "../logic/pages";
  import { around } from "../page/context";

  /**
   * A one-time link, to hand over now (ACS-6.2). It is only in the memory of this page: opened again, the
   * page no longer has it, says so and offers another.
   */
  interface Props {
    person: string;
  }
  const { person }: Props = $props();
  const { console } = around();
  const { texts, handed, entrance } = console;
  const link: Invitation | null = $derived($handed.link?.person === person ? $handed.link : null);
  const session = $derived($entrance.status === "in" ? $entrance.session : null);
  const back = $derived({ title: $texts.say("people.title"), to: PATHS.people });
</script>

{#if link !== null}
  {@const view = invitationView(link, session?.organization ?? "", session?.network ?? null, $texts)}
  <Shell title={view.title} lead={view.lead} {back}>
    <InvitationBody {view} invitation={link} />
  </Shell>
{:else}
  <Shell title={$texts.say("home.invite")} {back} narrow>
    <p>{$texts.say("invitation.gone")}</p>
    <div class="buttons">
      <ActionButton action={command($texts.say("pending.again"), { do: "give", order: "inviteAgain", path: { person } }, "primary")} />
      <ActionButton action={lead($texts.say("people.title"), personPath(person), "ghost")} />
    </div>
  </Shell>
{/if}
