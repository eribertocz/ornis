<script lang="ts">
  /** A fingerprint in groups, to be compared by eye. */
  interface Props {
    groups: readonly string[];
  }
  const { groups }: Props = $props();
</script>

<p class="fingerprint">{#each groups as group, index (index)}<span>{group}</span>{/each}</p>
