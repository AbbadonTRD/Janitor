<script lang="ts">
  import type { Run } from '../bridge/types.ts';
  import { join } from '../lib/format.ts';
  import { isOver, screen } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';
  import RunLine from './RunLine.svelte';
  import Track from './Track.svelte';

  let { run }: { run: Run } = $props();

  const now = $derived(screen(run, join, app.yes, app.outside));
  const over = $derived(isOver(run));
  const title = $derived(t(...now.title));
</script>

<!-- The run while the person does something else. -->
<section id="strip" class={['bottom', { yours: now.yours }]} aria-label={title}>
  {#if !over && !now.yours}
    <Track {run} label={title} />
    {#if run.items.length > 1 && run.current !== null}<span class="small num count">{t('partOf', { n: run.current + 1, m: run.items.length })}</span>{/if}
  {/if}
  <b class="clip">{title}</b>
  {#if over}
    <p class="now"><span class="clip">{now.texts.map((text) => t(...text)).join(' ')}</span></p>
  {:else}
    <RunLine {run} />
  {/if}
  {#if app.queue.length}<span class="small later">{t('queued', { n: app.queue.length })}</span>{/if}
  <button class={['button', { main: now.yours }]} onclick={() => (app.watching = true)}>{t('showRun')}</button>
  {#if over}<button class="drop" aria-label={t('close')} onclick={() => app.close()}><Glyph name="clear" /></button>{/if}
</section>
