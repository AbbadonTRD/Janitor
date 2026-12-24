<script lang="ts">
  import { time } from '../lib/format.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const STAGE = { registry: 'readRegistry', store: 'readStore', icons: 'readIcons', sizes: 'readSizes', done: 'readSizes' } as const;
  const now = $derived(app.reading.shown);
</script>

{#if now}
  <div class="reading">
    <p><span>{t(STAGE[now.stage])}</span>{#if now.total}<span class="small num">{t('partOf', { n: now.done, m: now.total })}</span>{/if}</p>
    <div class="track" role="progressbar" aria-label={t(STAGE[now.stage])} aria-valuemin="0" aria-valuemax={now.total || undefined} aria-valuenow={now.total ? now.done : undefined}>
      <div style:width="{now.total ? (now.done / now.total) * 100 : 0}%"></div>
    </div>
  </div>
{:else if app.reading.finished !== null}
  <p class="small">{t('upToDate', { n: app.programs.length, t: time(app.reading.finished) })}</p>
{/if}
