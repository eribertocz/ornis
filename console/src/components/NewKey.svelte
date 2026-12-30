<script lang="ts">
  import { onDestroy } from "svelte";
  import type { NewRecoveryKey } from "../../generated/interface";
  import { codeView } from "../logic/keys";
  import { confirmGroup, forgetKey } from "../logic/new-key";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";
  import { copy } from "../page/hand";
  import KeySheet from "./KeySheet.svelte";
  import Paper from "./Paper.svelte";
  import PlainButton from "./PlainButton.svelte";
  import Shell from "./Shell.svelte";

  /**
   * The new recovery key, shown once (BKP-2.2): covered until the person uncovers it, printed or copied, and
   * then one group is typed. The sheet does not move from one step to the next. Until the group is right
   * the earlier key stays in force; who goes away leaves everything as it was.
   */
  interface Props {
    made: NewRecoveryKey;
  }
  const { made }: Props = $props();
  const { console } = around();
  const { texts, entrance } = console;
  let shown = $state(false);
  let step = $state<"show" | "print" | "check">("show");
  let copied = $state(false);
  let typed = $state("");
  let problem = $state("");
  let checking = $state(false);
  const code = $derived(codeView(made.check_code));
  const organization = $derived($entrance.status === "in" ? $entrance.session.organization : "");
  const LENGTH = 4;
  let inForce = false;
  onDestroy(() => {
    if (!inForce && !checking) forgetKey(console);
  });

  async function copyKey(): Promise<void> {
    copied = await copy(made.groups.join(""));
    if (!copied) console.tell($texts.say("address.copy-refused"));
  }

  async function check(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const group = typed.replaceAll(/\s/gu, "");
    problem = "";
    if (checking) return;
    if (group.length < LENGTH) {
      problem = $texts.say("recovery-key.missing", { number: made.asked });
      return;
    }
    checking = true;
    problem = await confirmGroup(console, group);
    checking = false;
    inForce = problem === "" && console.trouble.get() === null;
  }
</script>

<Shell
  title={$texts.say(step === "check" ? "recovery-key.check" : "recovery-key.new")}
  lead={step === "check" ? $texts.say("recovery-key.check-lead", { number: made.asked }) : $texts.say("recovery-key.new-lead")}
  back={{ title: $texts.say("keys.recovery"), to: PATHS.recoveryKey }}
>
  {#if step === "print"}
    <Paper groups={made.groups} fingerprint={made.check_code.fingerprint} pairs={code.groups} {organization} day={code.day} onback={() => (step = "show")} />
  {:else}
    <form novalidate class="split sheet-first" onsubmit={(event) => void check(event)}>
      <KeySheet groups={made.groups} {organization} day={code.day} shown={shown && step === "show"} asked={step === "check" ? made.asked : null} bind:typed {problem} />
      {#key step}
        <div class="stack-16 arrives">
          {#if step === "check"}
            <p class="small muted">{$texts.say("recovery-key.case")}</p>
            <div class="buttons">
              <PlainButton label={$texts.say("recovery-key.check-go")} weight="primary" submits busy={checking} />
              <PlainButton label={$texts.say("recovery-key.again")} icon="chevron-left" weight="ghost" onpress={() => ([step, typed, problem] = ["show", "", ""])} />
            </div>
          {:else}
            <div class="buttons">
              <PlainButton label={$texts.say("keys.print-sheet")} icon="printer" idle={!shown} onpress={() => (step = "print")} />
              <PlainButton label={$texts.say("recovery-key.copy")} icon="copy" idle={!shown} done={copied ? $texts.say("app.copied") : ""} onpress={() => void copyKey()} />
            </div>
            <p class="small muted">{$texts.say("recovery-key.safest")}</p>
            <div class="buttons">
              {#if shown}
                <PlainButton label={$texts.say("keys.kept")} weight="primary" onpress={() => (step = "check")} />
              {:else}
                <PlainButton label={$texts.say("recovery-key.show")} weight="primary" onpress={() => (shown = true)} />
              {/if}
            </div>
            <p class="hidden" role="status">{shown ? $texts.say("recovery-key.shown") : ""}</p>
          {/if}
        </div>
      {/key}
    </form>
  {/if}
</Shell>
