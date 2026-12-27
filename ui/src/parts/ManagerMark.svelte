<script lang="ts">
  import { managerLogo } from '../lib/logos.ts';

  /** The key of its row. */
  let { of, size = 28 }: { of: string; size?: number } = $props();

  const its = $derived(managerLogo(of));
</script>

{#if its}<img class={['logo', { ink: its.ink }]} src={its.url} width={size} height={size} alt="" decoding="async" />{/if}
