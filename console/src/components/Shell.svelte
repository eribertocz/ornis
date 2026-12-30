<script lang="ts">
  import type { Snippet } from "svelte";
  import type { IconName } from "../../generated/icons";
  import { administers } from "../logic/console";
  import type { Path } from "../logic/pages";
  import { around } from "../page/context";
  import Icon from "./Icon.svelte";
  import Trouble from "./Trouble.svelte";

  /** A page of the console: the way back, its title, and why the last order did nothing. */
  interface Props {
    title: string;
    lead?: string;
    /** The icon and the key of a section of the first screen. */
    section?: { icon: IconName; key: string };
    back?: { title: string; to: Path };
    narrow?: boolean;
    /** What takes the place of the icon, such as the letters of a person. */
    face?: Snippet;
    children: Snippet;
  }
  const { title, lead = "", section, back, narrow = false, face, children }: Props = $props();
  const { texts, entrance } = around().console;
  const way = $derived(back ?? { title: $texts.say("app.back-home"), to: "/" as const });
</script>

<svelte:head><title>{$texts.say("app.of-installation", { page: title })}</title></svelte:head>

<main class="page" class:narrow>
  {#if administers($entrance)}
    <a class="link back" href={way.to}><Icon name="chevron-left" size="small" /><span>{way.title}</span></a>
  {/if}
  <div class="heading">
    {#if section}<span class="tile" data-share="{section.key}-icon"><Icon name={section.icon} size="large" /></span>{/if}
    {@render face?.()}
    <div class="stack-4">
      <h1 tabindex="-1"><span data-share={section && `${section.key}-title`}>{title}</span></h1>
      {#if lead !== ""}<p class="muted">{lead}</p>{/if}
    </div>
  </div>
  <Trouble />
  {@render children()}
</main>
