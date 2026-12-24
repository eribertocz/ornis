<script lang="ts">
  import { ICONS, type IconName } from "../../generated/icons";

  interface Props {
    name: IconName;
    size?: "small" | "normal" | "large";
    spins?: boolean;
  }
  const { name, size = "normal", spins = false }: Props = $props();
</script>

<svg class="icon {size}" class:spin={spins} viewBox="0 0 24 24" aria-hidden="true">
  {#each ICONS[name] as [element, attributes], index (index)}
    <svelte:element this={element} xmlns="http://www.w3.org/2000/svg" {...attributes} />
  {/each}
</svg>
