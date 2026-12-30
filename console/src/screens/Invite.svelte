<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Choice from "../components/Choice.svelte";
  import Field from "../components/Field.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import PlainButton from "../components/PlainButton.svelte";
  import Shell from "../components/Shell.svelte";
  import Told from "../components/Told.svelte";
  import { lead } from "../logic/command";
  import { inviteCommand, mailProblem, nameProblem } from "../logic/invitation";
  import { PATHS } from "../logic/pages";
  import { mayOf, roleName } from "../logic/roles";
  import { around } from "../page/context";

  /** Three actions: the name, the role and one button (ACS-6.6). */
  const { console } = around();
  const { texts, sending } = console;
  let name = $state("");
  let mail = $state("");
  let role = $state<"reader" | "author">("reader");
  let auditor = $state(false);
  let tried = $state(false);
  let form = $state<HTMLFormElement>();

  function invite(event: SubmitEvent): void {
    event.preventDefault();
    tried = true;
    if (nameProblem(name, $texts) !== "" || mailProblem(mail, $texts) !== "") {
      queueMicrotask(() => form?.querySelector<HTMLElement>("[aria-invalid=true]")?.focus());
      return;
    }
    void console.run(inviteCommand({ name, mail, role, auditor }));
  }
</script>

<Shell title={$texts.say("home.invite")} back={{ title: $texts.say("people.title"), to: PATHS.people }}>
  <Loaded name="getPeople" every={null}>
    {#snippet children(people)}
      {#if people.devices === "only_this_computer"}
        <Told tone="warning" title={$texts.say("invite.only-here")} why={$texts.say("invite.only-here-why")}>
          <div class="buttons"><ActionButton action={lead($texts.say("address.allow"), PATHS.devices, "primary")} /></div>
        </Told>
      {:else}
        <form novalidate class="stack-24" bind:this={form} onsubmit={invite}>
          <div class="split">
            <div class="stack-8">
              <Field label={$texts.say("field.name")} bind:value={name} problem={nameProblem(name, $texts)} {tried} />
              {#if people.mail}
                <Field label={$texts.say("invite.mail")} hint={$texts.say("invite.mail-hint")} bind:value={mail} problem={mailProblem(mail, $texts)} {tried} />
              {/if}
            </div>
            <div class="stack-8">
              <fieldset class="stack-12">
                <legend>{$texts.say("invite.may")}</legend>
                <Choice name="role" title={roleName("reader", $texts)} hint={mayOf("reader", $texts)} checked={role === "reader"} onchoose={() => (role = "reader")} recommended />
                <Choice name="role" title={roleName("author", $texts)} hint={mayOf("author", $texts)} checked={role === "author"} onchoose={() => (role = "author")} />
              </fieldset>
              <details>
                <summary class="link"><Icon name="chevron-right" size="small" /><span>{$texts.say("invite.more")}</span></summary>
                <div class="stack-12">
                  <fieldset class="stack-12">
                    <legend class="small">{$texts.say("people.apart")}</legend>
                    <Choice name="auditor" many title={roleName("auditor", $texts)} hint={mayOf("auditor", $texts)} checked={auditor} onchoose={(checked) => (auditor = checked)} />
                  </fieldset>
                  <p class="small muted">{$texts.say("invite.administrator")}</p>
                </div>
              </details>
            </div>
          </div>
          <div class="buttons">
            <PlainButton label={$texts.say("invite.go")} weight="primary" submits busy={$sending !== null} />
            <ActionButton action={lead($texts.say("app.cancel"), PATHS.people, "ghost")} />
          </div>
        </form>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
