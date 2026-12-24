<script lang="ts">
  import type { Session } from "../../generated/interface";
  import { initials, shown } from "../logic/shown";
  import { administers } from "../logic/console";
  import { around } from "../page/context";
  import AccountDialog from "./AccountDialog.svelte";

  /** The bar of every page: the product, the organization and the account. */
  interface Props {
    session: Session | null;
  }
  const { session }: Props = $props();
  const { texts, entrance } = around().console;
  let open = $state(false);
  const letters = $derived(initials(session?.name ?? ""));
</script>

<header class="top">
  <!-- Who only reads the record has no first screen (ADM-1.1). -->
  {#if session === null || administers($entrance)}
    <a class="brand" href="/" translate="no">Ornis</a>
  {:else}
    <span class="brand" translate="no">Ornis</span>
  {/if}
  <span class="organization small">{shown(session?.organization ?? "")}</span>
  {#if session}
    <button type="button" class="account" aria-haspopup="dialog" aria-label={$texts.say("account.open", { initials: letters, name: session.name })} onclick={() => (open = true)}>
      <span class="avatar" aria-hidden="true">{letters}</span>
    </button>
  {/if}
</header>
{#if open && session}<AccountDialog {session} onclose={() => (open = false)} />{/if}
