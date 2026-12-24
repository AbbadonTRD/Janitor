<script lang="ts">
  import type { ItemState } from '../bridge/types.ts';
  import Glyph from './Glyph.svelte';

  let { state: now }: { state?: ItemState } = $props();

  const GONE: (ItemState | undefined)[] = ['done', 'restart'];
  const STAYED: (ItemState | undefined)[] = ['stillThere', 'skipped', 'failed', 'notSaved'];
</script>

<!-- How it went with one program of a run. -->
{#if GONE.includes(now)}<span class="mark good"><Glyph name="check" /></span>{:else if STAYED.includes(now)}<span class="mark"><Glyph name="dash" /></span>{/if}
