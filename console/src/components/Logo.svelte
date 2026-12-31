<script lang="ts">
  import { INK } from "../../generated/logo";
  import mark from "../../../spec/behavior/brand/ornis-mark.svg";
  import markDark from "../../../spec/behavior/brand/ornis-mark-dark.svg";
  import small from "../../../spec/behavior/brand/ornis-mark-small.svg";
  import smallDark from "../../../spec/behavior/brand/ornis-mark-small-dark.svg";

  /**
   * The bird beside the written name (EXP-7.7), so it says nothing by itself: its own drawing below
   * 40 px and from there, for each ground, and in one ink with high contrast, the colors of the
   * system and paper. The stylesheet shows one of the three.
   */
  interface Props {
    size: "small" | "large";
  }
  const { size }: Props = $props();
  const files = $derived(size === "small" ? { light: small, dark: smallDark } : { light: mark, dark: markDark });
  const ink = $derived(INK[size]);
</script>

<span class="logo {size}" aria-hidden="true">
  <img class="on-light" src={files.light} alt="" />
  <img class="on-dark" src={files.dark} alt="" />
  <svg class="ink" viewBox={ink.box}>
    {#each ink.shapes as shape, index (index)}<path d={shape.d} fill="currentColor" fill-rule={shape.evenOdd ? "evenodd" : "nonzero"} />{/each}
  </svg>
</span>
