<script lang="ts">
  import { MARKS } from '../lib/marks.ts';

  let { id, name, size = 28 }: { id: string; name: string; size?: number } = $props();
</script>

{#if Object.hasOwn(MARKS, id)}
  <svg class="mark-of" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true"><path d={MARKS[id]} /></svg>
{:else}
  <span class="icon letter" style:width="{size}px" style:height="{size}px" style:font-size="{Math.max(11, Math.round(size / 2))}px" aria-hidden="true">{name.charAt(0).toUpperCase()}</span>
{/if}
