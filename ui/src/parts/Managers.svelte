<script lang="ts">
  import { untrack } from 'svelte';
  import type { PackageManager } from '../bridge/types.ts';
  import { GROUPS, nameOf, ROWS } from '../lib/managers.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import { line } from '../texts/managers.ts';
  import ManagerMark from './ManagerMark.svelte';

  const { managers } = app;
  /** winget is always there, all others are asked for. */
  const winget: PackageManager = { key: 'winget', there: true, on: true, parts: [], gets: [], commands: [], folder: null, needs: null };
  const shelves = $derived(
    GROUPS.map((group) => ({
      group,
      rows: ROWS.filter((r) => r.group === group).flatMap(({ key }) => (key === 'winget' ? [winget] : (managers.row(key) ?? []))),
    })),
  );
  /** Node.js alone is no pnpm yet, and somebody has to want it. */
  const comes = (row: PackageManager) => managers.comes(row, app.taken) && app.settings.managers[row.key] === true;
  /** Nothing looks like a switch that does not do anything. */
  const switches = (row: PackageManager) => row.key !== 'winget' && row.needs !== 'linux' && (row.there || row.gets.length > 0);

  function state(row: PackageManager): string {
    const { key } = row;
    const several = (parts: (string | false)[]) => parts.filter(Boolean).join(', ');
    const updates = (n: number) => n > 0 && t('updatesAre', { n });
    if (key === 'winget') return several([t('managerAlways'), updates((app.updates.list ?? []).filter((u) => u.source === 'winget').length)]);
    if (comes(row)) return t('installing');
    if (row.needs === 'linux') return t('noLinux');
    if (!row.there) return t('notHere');
    if (!row.on) return t('managerOff');
    if (key === 'store') return t('appsAre', { n: app.programs.filter((p) => p.kind === 'store').length });
    const known = managers.known[key];
    if (managers.troubles[key]) return t('managerSilent');
    if (!known) return t('managerReads');
    return several([t('packagesAre', { n: known.packages.filter((p) => p.canGo).length }), updates(known.updates.length)]);
  }

  /** Installing one of these is a decision of its own, the reason stands on the right. */
  function turn(row: PackageManager) {
    managers.shown = row.key;
    if (!row.on && row.key === 'choco') managers.asks = row.key;
    else app.switchManager(row.key, !row.on);
  }

  // Whoever opens the page before the list of programs is read does not have to wait for that.
  $effect(() =>
    untrack(() => {
      if (!managers.rows) void managers.check();
    }),
  );
</script>

<div class="table page">
  <div class="head">
    <div class="bar">
      <h1>{t('managers')}</h1>
      <p class="small clip">{t('managersLine')}</p>
      {#if managers.rows}<button class="button" aria-disabled={managers.checking || undefined} onclick={() => managers.checking || app.lookAround()}>{t('checkAgain')}</button>{/if}
    </div>
  </div>
  <div class="rows managers" tabindex="-1">
    {#if managers.rows}
      {#each shelves as { group, rows } (group)}
        <h2 id="shelf-{group}">{t(group)}</h2>
        <ul aria-labelledby="shelf-{group}">
          {#each rows as row (row.key)}
            {const selected = $derived(managers.shown === row.key)}
            <li class={['manager', { selected }]} data-key={row.key}>
              <button class="choose" aria-pressed={selected} onclick={() => ((managers.asks = null), (managers.shown = row.key))}>
                <ManagerMark of={row.key} />
                <span class="words"><b class="clip">{nameOf(row.key)}</b><span class="small clip">{line(row.key)}</span></span>
                <span class="small num">{state(row)}</span>
              </button>
              {#if switches(row)}
                {const locked = $derived(comes(row))}
                <button class="toggle" role="switch" aria-checked={row.on || locked} aria-label={nameOf(row.key)} aria-disabled={locked || undefined} data-tip={locked ? t('taken') : undefined} onclick={() => locked || turn(row)}></button>
              {/if}
            </li>
          {/each}
        </ul>
      {/each}
    {:else if managers.failed}
      <div class="empty">
        <p>{t('managersFailed')}</p>
        <div class="buttons"><button class="button" onclick={() => managers.check()}>{t('tryAgain')}</button></div>
      </div>
    {:else}
      <p class="empty" role="status">{t('managersLoading')}</p>
    {/if}
  </div>
</div>
