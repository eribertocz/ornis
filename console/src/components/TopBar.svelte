<script lang="ts">
  import type { Session } from "../../generated/interface";
  import { initials, shown } from "../logic/shown";
  import { administers } from "../logic/console";
  import { around } from "../page/context";
  import AccountDialog from "./AccountDialog.svelte";
  import Logo from "./Logo.svelte";

  /** The bar of every page: the product, the organization and the account. */
  interface Props {
    session: Session | null;
  }
  const { session }: Props = $props();
  const { texts, entrance, page } = around().console;
  let open = $state(false);
  // A link of the dialog of the account opens its page, without the dialog over it.
  $effect(() => {
    void $page;
    open = false;
  });
  const letters = $derived(initials(session?.name ?? ""));
</script>

<header class="top">
  <!-- Who only reads the record has no first screen (ADM-1.1). -->
  {#if session === null || administers($entrance)}
    <a class="brand" href="/" translate="no"><Logo size="small" />Ornis</a>
  {:else}
    <span class="brand" translate="no"><Logo size="small" />Ornis</span>
  {/if}
  <span class="organization small">{shown(session?.organization ?? "")}</span>
  {#if session}
    <button type="button" class="account" aria-haspopup="dialog" aria-label={$texts.say("account.open", { initials: letters, name: session.name })} onclick={() => (open = true)}>
      <span class="avatar" aria-hidden="true">{letters}</span>
    </button>
  {/if}
</header>
{#if open && session}<AccountDialog {session} onclose={() => (open = false)} />{/if}
