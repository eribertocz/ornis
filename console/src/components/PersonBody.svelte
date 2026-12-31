<script lang="ts">
  import type { Person, RoleChange } from "../../generated/interface";
  import { command } from "../logic/command";
  import { personView, roleCommand } from "../logic/people";
  import { mayOf, roleName } from "../logic/roles";
  import { around } from "../page/context";
  import { fades, settles } from "../page/motion";
  import ActionButton from "./ActionButton.svelte";
  import Choice from "./Choice.svelte";
  import Icon from "./Icon.svelte";
  import LostDialog from "./LostDialog.svelte";
  import PlainButton from "./PlainButton.svelte";

  /** The role to choose, with Auditor apart, and everything that affects the person, in one place. */
  interface Props {
    person: Person;
  }
  const { person }: Props = $props();
  const { console } = around();
  const { texts, sending } = console;
  const ROLES = ["reader", "author", "administrator"] as const;
  /** What the person chose here; null while it is what the installation says. */
  let role = $state<RoleChange["role"] | null>(null);
  let auditor = $state<boolean | null>(null);
  let losing = $state(false);
  const view = $derived(personView(person, $texts));
  const chosen = $derived({ role: role ?? (person.role === "auditor" ? "reader" : person.role), auditor: auditor ?? person.auditor });
  const same = $derived(chosen.role === person.role && chosen.auditor === person.auditor);
  const saving = $derived($sending?.command.do === "give" && $sending.command.order === "changeRole");

  function save(event: SubmitEvent): void {
    event.preventDefault();
    if (!same) void console.run(roleCommand(person, chosen, $texts));
  }
</script>

{#if view.confirm}<div class="buttons"><ActionButton action={view.confirm} /></div>{/if}
<div class="split">
  <form novalidate class="stack-24" onsubmit={save}>
    <fieldset class="stack-12">
      <legend>{$texts.say("people.role")}</legend>
      {#each ROLES as one (one)}
        <Choice name="role" title={roleName(one, $texts)} hint={mayOf(one, $texts)} checked={chosen.role === one} onchoose={() => (role = one)} />
      {/each}
    </fieldset>
    <fieldset class="stack-12">
      <legend class="small">{$texts.say("people.apart")}</legend>
      <Choice name="auditor" many title={roleName("auditor", $texts)} hint={mayOf("auditor", $texts)} checked={chosen.auditor} onchoose={(checked) => (auditor = checked)} />
    </fieldset>
    <p class="small muted">{$texts.say("people.applies")}</p>
    <div class="buttons"><PlainButton label={$texts.say("app.save-change")} weight="primary" submits idle={same} busy={saving} /></div>
  </form>
  <div class="stack-24">
    <section class="stack-16">
      <h2>{$texts.say("people.devices")}</h2>
      {#if view.passkeys.length === 0}<p class="muted">{$texts.say("people.no-passkey")}</p>{/if}
      <ul class="entries">
        {#each view.passkeys as passkey (passkey.key)}
          <li animate:settles out:fades>
            <span class="muted"><Icon name={passkey.icon} /></span>
            <div class="words-of"><p class="strong">{passkey.title}</p><p class="small muted">{passkey.used}</p></div>
          </li>
        {/each}
      </ul>
      <div class="buttons">
        {#if view.passkeys.length > 0}<PlainButton label={$texts.say("people.lost")} onpress={() => (losing = true)} />{/if}
        {#if view.newLink}<ActionButton action={command($texts.say("people.new-link"), view.newLink, "ghost")} />{/if}
      </div>
    </section>
    <section class="stack-16">
      <h2>{$texts.say("people.access")}</h2>
      <div class="buttons"><ActionButton action={view.door} /><ActionButton action={view.remove} /></div>
      <p class="small muted">{$texts.say("people.access-hint")}</p>
    </section>
  </div>
</div>
{#if losing}<LostDialog {person} onclose={() => (losing = false)} />{/if}
