<script lang="ts">
  import ActionButton from "../components/ActionButton.svelte";
  import Breakable from "../components/Breakable.svelte";
  import CopyButton from "../components/CopyButton.svelte";
  import Facts from "../components/Facts.svelte";
  import Fingerprint from "../components/Fingerprint.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Shell from "../components/Shell.svelte";
  import { addressView } from "../logic/address";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** The address, its certificate and the way to add a device (NET-2.4). */
  const { console } = around();
  const { texts } = console;
</script>

<Shell title={$texts.say("address.title")} section={{ icon: "globe", key: "address" }}>
  <Loaded name="getAddress">
    {#snippet children(address)}
      {@const view = addressView(address, console.pages, $texts)}
      <section class="panel stack-16" aria-label={$texts.say("address.of-ornis")}>
        <p class="small muted">{$texts.say("address.of-ornis")}</p>
        <p class="address"><Breakable text={view.address} /></p>
        <div class="buttons">
          <CopyButton label={$texts.say("address.copy")} done={$texts.say("address.copied")} text={view.address} />
        </div>
      </section>
      <div class="split">
        {#if view.devices}
          <section class="stack-16">
            <h2>{view.devices.title}</h2>
            <p>{view.devices.hint}</p>
            <div class="buttons">
              {#if view.devices.adds}<ActionButton action={view.devices.action} icon="plus" />{:else}<ActionButton action={view.devices.action} />{/if}
            </div>
            {#if view.devices.help}<a class="link" href={PATHS.names}>{view.devices.help}</a>{/if}
          </section>
        {/if}
        <section class="stack-16">
          <h2>{$texts.say("address.certificate")}</h2>
          <Facts facts={view.facts} />
          {#if view.fingerprint}
            <details>
              <summary class="link"><Icon name="chevron-right" size="small" /><span>{$texts.say("address.see-code")}</span></summary>
              <div class="stack-8">
                <p class="small muted">{$texts.say("address.technical")}</p>
                <Fingerprint groups={view.fingerprint} />
              </div>
            </details>
          {/if}
        </section>
      </div>
    {/snippet}
  </Loaded>
</Shell>
