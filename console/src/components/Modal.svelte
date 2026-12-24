<script lang="ts">
  import type { Snippet } from "svelte";

  /** A dialog of the browser: it keeps the focus inside, closes with Escape and gives the focus back. */
  interface Props {
    title: string;
    onclose: () => void;
    children: Snippet;
  }
  const { title, onclose, children }: Props = $props();
  const name = $props.id();
  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    const opened = dialog;
    const before = document.activeElement;
    opened?.showModal();
    return () => {
      opened?.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });
</script>

<dialog bind:this={dialog} aria-labelledby={name} oncancel={(event) => { event.preventDefault(); onclose(); }}>
  <div class="stack-16">
    <h2 id={name}>{title}</h2>
    {@render children()}
  </div>
</dialog>
