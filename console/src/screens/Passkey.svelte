<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { OwnPasskeys } from "../../generated/interface";
  import ActionButton from "../components/ActionButton.svelte";
  import Arrival from "../components/Arrival.svelte";
  import BesideLink from "../components/BesideLink.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Shell from "../components/Shell.svelte";
  import Steps from "../components/Steps.svelte";
  import { lead, type Action } from "../logic/command";
  import { refusePasskey } from "../logic/notices";
  import { PATHS } from "../logic/pages";
  import { ownPasskeys } from "../logic/people";
  import { around } from "../page/context";
  import { fades, settles } from "../page/motion";

  /**
   * The own passkeys, and another one (ADM-5.1). The page where it is made is of the provider and opens
   * beside this one, which sees through `ornis` that the passkey exists.
   */
  const { console } = around();
  const { texts } = console;
  const EVERY = 3000;
  /** The address of `ornis` that leads to the page of the provider. */
  const NEW_PASSKEY = "/account/passkey/new";
  let before = $state<number | null>(null);
  let added = $state(false);

  /** "I do not want it", while the notice that recommends it is there (ADM-5.1). */
  let refusal = $state.raw<Action | null>(null);
  onMount(async () => {
    const home = await console.readOnce("getInstallation", {});
    if (home !== null) refusal = refusePasskey(home, texts.get());
  });

  /** The first answer says how many there were; one more is the new one. */
  function look({ passkeys }: OwnPasskeys): void {
    const known = untrack(() => before);
    if (known !== null && passkeys.length > known) added = true;
    before = passkeys.length;
  }
</script>

<Shell title={$texts.say("passkey.title")} lead={$texts.say("passkey.lead")}>
  <div class="split">
    <Steps steps={[$texts.runs("passkey.step-1"), $texts.runs("passkey.step-2"), $texts.runs("passkey.step-3")]} />
    <section class="stack-8">
      <h2>{$texts.say("passkey.android")}</h2>
      <ul class="example" aria-label={$texts.say("passkey.android-example")}>
        <li class="pick"><Icon name="smartphone" /><span class="words-of">{$texts.say("passkey.android-1")}</span><span class="badge">{$texts.say("passkey.pick")}</span></li>
        <li><Icon name="key-round" /><span>{$texts.say("passkey.android-2")}</span></li>
      </ul>
      <p class="small muted">{$texts.say("passkey.android-why")}</p>
    </section>
  </div>
  {#if added}
    <div class="half arrives"><Arrival here words={$texts.say("passkey.registered")} /></div>
    <div class="buttons"><ActionButton action={lead($texts.say("app.finished"), PATHS.home, "primary")} /></div>
  {:else}
    <BesideLink label={$texts.say("passkey.register")} to={NEW_PASSKEY}>
      <ActionButton action={lead($texts.say("passkey.not-now"), PATHS.home)} />
      {#if refusal !== null}<ActionButton action={refusal} />{/if}
    </BesideLink>
  {/if}
  <section class="stack-16">
    <h2>{$texts.say("passkey.own")}</h2>
    <Loaded name="getOwnPasskeys" every={EVERY} ontold={look}>
      {#snippet children(own)}
        <ul class="entries half">
          {#each ownPasskeys(own, $texts) as passkey (passkey.key)}
            <li animate:settles in:fades={{ arrives: true }} out:fades>
              <span class="muted"><Icon name={passkey.icon} /></span>
              <div class="words-of"><p class="strong">{passkey.title}</p><p class="small muted">{passkey.used}</p></div>
            </li>
          {/each}
        </ul>
      {/snippet}
    </Loaded>
  </section>
</Shell>
