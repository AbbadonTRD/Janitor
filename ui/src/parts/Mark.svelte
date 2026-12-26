<script lang="ts">
  import { logo } from '../lib/logos.ts';
  import Picture from './Picture.svelte';

  let { id, name, program = null, size = 28 }: { id: string; name: string; program?: string | null; size?: number } = $props();

  const its = $derived(logo(id));
</script>

{#if its}
  <img class={['logo', { ink: its.ink }]} src={its.url} width={size} height={size} alt="" decoding="async" />
{:else if program}
  <Picture program={{ id: program, name }} {size} />
{:else}
  <span class="icon letter" style:width="{size}px" style:height="{size}px" style:font-size="{Math.max(11, Math.round(size / 2))}px" aria-hidden="true">{name.charAt(0).toUpperCase()}</span>
{/if}
