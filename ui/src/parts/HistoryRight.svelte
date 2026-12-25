<script lang="ts">
  import { untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import type { BackupProgram, RunItem } from '../bridge/types.ts';
  import { date, join, size, time } from '../lib/format.ts';
  import { short } from '../lib/leftovers.svelte.ts';
  import { market } from '../lib/market.svelte.ts';
  import { ended, isGone, itemState, note, startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Confirm from './Confirm.svelte';
  import Glyph from './Glyph.svelte';
  import ItemMark from './ItemMark.svelte';
  import Leftovers from './Leftovers.svelte';
  import LeftoversDo from './LeftoversDo.svelte';
  import ReportThis from './ReportThis.svelte';

  const { history, left } = app;
  const past = $derived(history.shown);
  const run = $derived(past?.run ?? null);
  const backup = $derived(past?.backup ?? null);
  const busy = $derived(history.restoring !== null || history.deleting || app.running || left.clearing);
  /** The leftovers of this very backup are in view. */
  const looking = $derived(backup !== null && left.backup === backup.id);
  $effect(() => {
    if (!looking) untrack(() => left.hide());
  });
  $effect(() => {
    if (left.cleared) untrack(() => void history.load());
  });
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
  const reason = (code: string) => t(...startNote(code));
  const away = (id: string) => (backup?.cleared ?? []).filter((c) => c.program === id);
  async function bringBack(backup: number, id: string) {
    await history.bringBack(backup, id);
  }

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
    {#if run?.kind === 'remove' && (run.restorePoint === 'made' || run.restorePoint === 'exists')}
      <p class="small">{t('pointThere')} <button class="link" onclick={() => bridge.openRestore().catch(console.error)}>{t('pointOpen')}</button></p>
    {:else if run?.kind === 'remove' && run.restorePoint === 'off'}
      <p class="small">{t('pointOff')}</p>
    {/if}
  </div>
  {#if looking}
    <!-- One thing at a time, the programs come back with the way out. -->
    <div class="body result"><Leftovers /></div>
    <div class="do">
      <LeftoversDo />
      {#if !left.clearing}<button class="back" onclick={() => left.hide()}><Glyph name="back" />{t('back')}</button>{/if}
    </div>
  {:else}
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
          {#if away(id).length && backup}
            {const kb = $derived(away(id).reduce((sum, c) => sum + c.kb, 0))}
            <span>{kb ? t('leftAway', { n: away(id).length, g: size(kb) }) : t('leftAwayOnly', { n: away(id).length })}</span>
            <button class="link" aria-label={t('leftBackOf', { x: name })} aria-disabled={busy || undefined} data-tip={app.running ? t('locked') : undefined} onclick={() => busy || bringBack(backup.id, id)}>{t('leftBack')}</button>
          {/if}
          {#if history.stayed?.program === id}
            <p class="notice" role="alert">{t('leftBackFailed')} {#each history.stayed.list as { path, note: why } (path)}<span>{path && `${short(path)}: `}{reason(why)}</span>{/each}</p>
          {/if}
        </li>
      {/each}
    </ul>
    {#if run}<div class="do"><ReportThis {run} /></div>{/if}
    {#if backup}
      <div class="do">
        {#if run?.kind === 'remove' && run.items.some(isGone)}
          <div class="buttons"><button class="button" onclick={() => left.show(backup.id)}>{t('leftFind')}</button></div>
        {/if}
        {#if history.error?.program === null}<p class="notice" role="alert">{t('deleteFailed')} {reason(history.error.code)}</p>{/if}
        <p class="small">{run ? `${t('backupTitle')}. ` : ''}{t('backupSize', { g: size(backup.sizeKb) })} {#if until}{t('backupUntil', { d: until })}{/if}</p>
        {#key backup.id}
          <Confirm {busy} label={t('deleteBackup')} question={t('deleteBackupNow')} yes={t('deleteYes')} go={() => void history.delete(backup.id)} />
        {/key}
      </div>
    {/if}
  {/if}
{:else}
  <div class="about">
    <h2 tabindex="-1">{t('history')}</h2>
    <p>{t('nothingToDoNow')}</p>
  </div>
{/if}
