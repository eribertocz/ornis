<script lang="ts">
  import { breakable, shown } from "../logic/shown";

  /** An address or a code that may go to the next line after its marks. */
  interface Props {
    text: string;
  }
  const { text }: Props = $props();
  const pieces = $derived(breakable(shown(text)));
</script>

<bdi>{#each pieces as piece, index (index)}{#if index > 0}<wbr />{/if}{piece}{/each}</bdi>
