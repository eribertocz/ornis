<script lang="ts">
  import { onDestroy } from "svelte";
  import type { Console } from "./logic/console";
  import type { Page } from "./logic/pages";
  import QuestionDialog from "./components/QuestionDialog.svelte";
  import ToastBox from "./components/ToastBox.svelte";
  import TopBar from "./components/TopBar.svelte";
  import Failed from "./screens/Failed.svelte";
  import SigningOut from "./screens/SigningOut.svelte";
  import { provide } from "./page/context";
  import BackupSettings from "./screens/BackupSettings.svelte";
  import CheckCode from "./screens/CheckCode.svelte";
  import Guide from "./screens/Guide.svelte";
  import InvitationPage from "./screens/InvitationPage.svelte";
  import Invite from "./screens/Invite.svelte";
  import Keys from "./screens/Keys.svelte";
  import Passkey from "./screens/Passkey.svelte";
  import Pause from "./screens/Pause.svelte";
  import Names from "./screens/Names.svelte";
  import NamesComputer from "./screens/NamesComputer.svelte";
  import NamesRouter from "./screens/NamesRouter.svelte";
  import People from "./screens/People.svelte";
  import Person from "./screens/Person.svelte";
  import RecoveryKey from "./screens/RecoveryKey.svelte";
  import Restore from "./screens/Restore.svelte";
  import Seals from "./screens/Seals.svelte";
  import Absent from "./screens/Absent.svelte";
  import Address from "./screens/Address.svelte";
  import Backups from "./screens/Backups.svelte";
  import Devices from "./screens/Devices.svelte";
  import Home from "./screens/Home.svelte";
  import HomeWaiting from "./screens/HomeWaiting.svelte";
  import OtherTasks from "./screens/OtherTasks.svelte";
  import Record from "./screens/Record.svelte";
  import Refused from "./screens/Refused.svelte";
  import Report from "./screens/Report.svelte";
  import Services from "./screens/Services.svelte";
  import SignedOut from "./screens/SignedOut.svelte";
  import TaskPage from "./screens/TaskPage.svelte";
  import Unloaded from "./screens/Unloaded.svelte";
  import Versions from "./screens/Versions.svelte";

  /** The page that is open, for whoever is signed in. */
  interface Props {
    console: Console;
  }
  const { console }: Props = $props();
  // The console is made once, when the page opens.
  // svelte-ignore state_referenced_locally
  const { texts, entrance, page, question } = console;
  // svelte-ignore state_referenced_locally
  onDestroy(provide(console));

  $effect(() => {
    document.documentElement.lang = $texts.language;
  });
</script>

{#snippet opened(page: Page)}
  {#if page.name === "home"}
    <Home />
  {:else if page.name === "services"}
    <Services />
  {:else if page.name === "address"}
    <Address />
  {:else if page.name === "devices"}
    <Devices />
  {:else if page.name === "backups"}
    <Backups />
  {:else if page.name === "record"}
    <Record />
  {:else if page.name === "versions"}
    <Versions />
  {:else if page.name === "other"}
    <OtherTasks />
  {:else if page.name === "report"}
    <Report />
  {:else if page.name === "guide"}
    <Guide />
  {:else if page.name === "names"}
    <Names />
  {:else if page.name === "namesComputer"}
    <NamesComputer />
  {:else if page.name === "namesRouter"}
    <NamesRouter />
  {:else if page.name === "backupSettings"}
    <BackupSettings />
  {:else if page.name === "checkCode"}
    <CheckCode />
  {:else if page.name === "seals"}
    <Seals />
  {:else if page.name === "restore"}
    <Restore />
  {:else if page.name === "keys"}
    <Keys />
  {:else if page.name === "recoveryKey"}
    <RecoveryKey />
  {:else if page.name === "pause"}
    <Pause />
  {:else if page.name === "people"}
    <People />
  {:else if page.name === "invite"}
    <Invite />
  {:else if page.name === "passkey"}
    <Passkey />
  {:else if page.name === "person"}
    <Person person={page.person} />
  {:else if page.name === "invitation"}
    <InvitationPage person={page.person} />
  {:else if page.name === "task"}
    <TaskPage task={page.task} />
  {:else}
    <Absent />
  {/if}
{/snippet}

{#if $entrance.status === "out"}
  <SignedOut reason={$entrance.reason} />
{:else if $entrance.status === "refused"}
  <Refused session={$entrance.session} />
{:else if $entrance.status === "leaving"}
  <SigningOut />
{:else}
  <TopBar session={$entrance.status === "in" ? $entrance.session : null} />
  {#if $entrance.status === "loading"}
    <HomeWaiting />
  {:else if $entrance.status === "failed"}
    <Unloaded onretry={() => void console.enter()} />
  {:else}
    {#key $page}
      <svelte:boundary>
        {@render opened($page)}
        {#snippet failed(_, reset)}<Failed onretry={reset} />{/snippet}
      </svelte:boundary>
    {/key}
  {/if}
  {#if $question}<QuestionDialog question={$question} />{/if}
  <ToastBox />
{/if}
