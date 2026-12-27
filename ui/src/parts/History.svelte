<script lang="ts">
  import { untrack } from 'svelte';
  import { date, join, time } from '../lib/format.ts';
  import type { Past } from '../lib/history.svelte.ts';
  import { ended } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const { history } = app;
  const glyph = ({ run }: Past) => (!run || run.kind === 'restore' ? 'backup' : run.kind === 'uninstall' ? 'remove' : run.kind);
  // Read when the page opens and again when a run has ended, because it belongs in the list.
  $effect(() => {
    void app.running;
    untrack(() => void history.load());
  });
  const names = ({ run, backup }: Past) => join((run?.items ?? backup?.programs ?? []).map((i) => i.name));
</script>

<div class="table page">
  <div class="head"><div class="bar"><h1>{t('history')}</h1></div></div>
  <div class="rows" tabindex="-1">
    {#each history.list ?? [] as past (past.id)}
      <button class={['entry', { selected: past === history.shown }]} aria-pressed={past === history.shown} onclick={() => history.show(past.id)}>
        <Glyph name={glyph(past)} />
        <span class="words">
          <b>{past.run ? t(...ended(past.run)) : t('backupTitle')}</b>
          <span class="small clip">{names(past)}</span>
        </span>
        <span class="small num">{date(past.at.slice(0, 10))}, {time(Date.parse(past.at))}</span>
      </button>
    {:else}
      <div class="empty">
        <p aria-live="polite">{t(history.failed ? 'historyFailed' : history.list ? 'historyNone' : 'historyLoading')}</p>
        {#if history.failed}<div class="buttons"><button class="button" onclick={() => history.load()}>{t('tryAgain')}</button></div>{/if}
      </div>
    {/each}
  </div>
</div>
