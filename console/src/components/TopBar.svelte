<script lang="ts">
  import type { Session } from "../../generated/interface";
  import { initials, shown } from "../logic/shown";
  import { around } from "../page/context";
  import AccountDialog from "./AccountDialog.svelte";

  /** The bar of every page: the product, the organization and the account. */
  interface Props {
    session: Session | null;
  }
  const { session }: Props = $props();
  const { texts } = around().console;
  let open = $state(false);
  const letters = $derived(initials(session?.name ?? ""));
</script>

<header class="top">
  <a class="brand" href="/" translate="no">Ornis</a>
  <span class="organization small">{shown(session?.organization ?? "")}</span>
  {#if session}
    <button type="button" class="account" aria-haspopup="dialog" aria-label={$texts.say("account.open", { initials: letters, name: session.name })} onclick={() => (open = true)}>
      <span class="avatar" aria-hidden="true">{letters}</span>
    </button>
  {/if}
</header>
{#if open && session}<AccountDialog {session} onclose={() => (open = false)} />{/if}
