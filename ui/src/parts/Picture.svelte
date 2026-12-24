<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import type { Program } from '../bridge/types.ts';
  import { app } from '../lib/state.svelte.ts';

  let { program, size = 22 }: { program: Pick<Program, 'id' | 'name'>; size?: number } = $props();

  const icon = $derived(app.icons.get(program.id));
  // Most names start with the same company, the next word says more.
  const letter = $derived(program.name.replace(/^(Microsoft |\.)/, '').charAt(0) || '?');
</script>

{#if icon}
  <img class="icon {icon.plate}" src={bridge.icon(program.id, icon.revision)} width={size} height={size} alt="" decoding="async" />
{:else}
  <span class="icon letter" style:width="{size}px" style:height="{size}px" style:font-size="{Math.max(11, Math.round(size / 2))}px" aria-hidden="true">{letter}</span>
{/if}
