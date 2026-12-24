<script lang="ts">
  import type { BackupProgram, RunItem } from '../bridge/types.ts';
  import { date, join, size, time } from '../lib/format.ts';
  import { market } from '../lib/market.svelte.ts';
  import { ended, itemState, note } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Confirm from './Confirm.svelte';
  import ItemMark from './ItemMark.svelte';
  import ReportThis from './ReportThis.svelte';

  const { history } = app;
  const past = $derived(history.shown);
  const run = $derived(past?.run ?? null);
  const backup = $derived(past?.backup ?? null);
  const busy = $derived(history.restoring !== null || history.deleting || app.running);
  /** The programs of the run, each with what was saved of it. */
  const entries = $derived.by(() => {
    const saved = new Map(backup?.programs.map((p) => [p.id, p]));
    const items: { id: string; name: string; item?: RunItem; saved?: BackupProgram }[] = (run?.items ?? []).map((item) => ({ id: item.id, name: item.name, item, saved: saved.get(item.id) }));
    for (const p of backup?.programs ?? []) if (!items.some((i) => i.id === p.id)) items.push({ id: p.id, name: p.name, saved: p });
    return items;
  });
  const until = $derived.by(() => {
    const { keepBackups } = app.settings;
    if (!backup || keepBackups === null) return null;
    const day = new Date(`${backup.at.slice(0, 10)}T00:00:00Z`);
    day.setUTCDate(day.getUTCDate() + keepBackups);
    return date(day.toISOString().slice(0, 10));
  });
  const reason = (code: string) => (code === 'busy' ? t('startBusy') : t('noteUnknown', { x: code }));

  /** The catalog knows names without versions. */
  function find(name: string) {
    market.group = 'all';
    market.search(name.replace(/\s+(v?\d|\().*$/i, ''));
    app.open('install');
  }
</script>

{#if past}
  <div class="about">
    <h2 tabindex="-1">{run ? t(...ended(run)) : t('backupTitle')}</h2>
    <p class="small">{date(past.at.slice(0, 10))}, {time(Date.parse(past.at))}</p>
    {#if run?.alsoGone.length}<p>{t('alsoGone', { L: join(run.alsoGone) })}</p>{/if}
  </div>
  <ul class="body run">
    {#each entries as { id, name, item, saved } (id)}
      <li>
        <b>{name}</b>
        <ItemMark state={item?.state} />
        {#if item && run}
          <span>{t(itemState(item, run))}{#if item.note}. {t(...note(item.note, run.kind))}{:else if item.from && item.to}, {t('fromTo', { x: item.from, y: item.to })}{/if}</span>
        {/if}
        <!-- One quiet way on for each program, and nothing where nothing was saved. -->
        {#if saved?.hasSettings && backup}
          {#if saved.restored}<span>{t('restored')}</span>
          {:else if saved.installed}
            <button class="link" aria-label={t('restoreOf', { x: name })} aria-disabled={busy || undefined} data-tip={app.running ? t('locked') : undefined} onclick={() => busy || history.restore(backup.id, id)}>{t('restoreSettings')}</button>
          {:else}
            <button class="link" aria-label={t('findOf', { x: name })} onclick={() => find(name)}>{t('installFirst')}</button>
          {/if}
          {#if history.error?.program === id}<p class="notice" role="alert">{t('restoreFailed', { x: name })} {reason(history.error.code)}</p>{/if}
        {/if}
      </li>
    {/each}
  </ul>
  {#if run}<div class="do"><ReportThis {run} /></div>{/if}
  {#if backup}
    <div class="do">
      {#if history.error?.program === null}<p class="notice" role="alert">{t('deleteFailed')} {reason(history.error.code)}</p>{/if}
      <p class="small">{run ? `${t('backupTitle')}. ` : ''}{t('backupSize', { g: size(backup.sizeKb) })} {#if until}{t('backupUntil', { d: until })}{/if}</p>
      {#key backup.id}
        <Confirm {busy} label={t('deleteBackup')} question={t('deleteBackupNow')} yes={t('deleteYes')} go={() => void history.delete(backup.id)} />
      {/key}
    </div>
  {/if}
{:else}
  <div class="about">
    <h2 tabindex="-1">{t('history')}</h2>
    <p>{t('nothingToDoNow')}</p>
  </div>
{/if}
