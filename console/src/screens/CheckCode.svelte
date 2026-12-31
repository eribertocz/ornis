<script lang="ts">
  import Loaded from "../components/Loaded.svelte";
  import NewCode from "../components/NewCode.svelte";
  import Paper from "../components/Paper.svelte";
  import Shell from "../components/Shell.svelte";
  import { codeView } from "../logic/keys";
  import { PATHS } from "../logic/pages";
  import { around } from "../page/context";

  /** The check code in use, to be printed again; and a new one, until its sheet is kept (BKP-2.6). */
  const { console } = around();
  const { texts, entrance } = console;
  const organization = $derived($entrance.status === "in" ? $entrance.session.organization : "");
</script>

<Shell title={$texts.say("keep.code")} back={{ title: $texts.say("backups.folder"), to: PATHS.backupSettings }}>
  <Loaded name="getKeys">
    {#snippet children(keys)}
      {#if keys.new_code !== null}
        <NewCode {keys} />
      {:else}
        <Loaded name="getBackupSettings" every={null}>
          {#snippet children(settings)}
            {@const code = codeView(settings.check_code)}
            <Paper groups={null} fingerprint={settings.check_code.fingerprint} pairs={code.groups} {organization} day={code.day} onback={() => console.show(PATHS.backupSettings)} />
          {/snippet}
        </Loaded>
      {/if}
    {/snippet}
  </Loaded>
</Shell>
