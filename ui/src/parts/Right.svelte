<script lang="ts">
  import { tick } from 'svelte';
  import { size } from '../lib/format.ts';
  import { glass } from '../lib/glass.ts';
  import { startNote, TITLE_ROOM } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';
  import DevicesRight from './DevicesRight.svelte';
  import HistoryRight from './HistoryRight.svelte';
  import ManagersRight from './ManagersRight.svelte';
  import PackagesRight from './PackagesRight.svelte';
  import Picture from './Picture.svelte';
  import Preview from './Preview.svelte';
  import Reading from './Reading.svelte';
  import ReportRight from './ReportRight.svelte';
  import RunView from './RunView.svelte';
  import SpaceRight from './SpaceRight.svelte';
  import UpdatesRight from './UpdatesRight.svelte';

  let { narrow }: { narrow: boolean } = $props();

  const picked = $derived.by(() => {
    const byId = new Map(app.programs.map((p) => [p.id, p]));
    return app.selection.list.flatMap((id) => (app.changing.has(id) ? [] : (byId.get(id) ?? [])));
  });

  const ORIGIN = { replaced: 'dataReplaced', newerVersion: 'dataNewer', locked: 'dataLocked' } as const;
  const notes = $derived([
    ...(app.origin in ORIGIN ? [t(ORIGIN[app.origin as keyof typeof ORIGIN])] : []),
    ...(app.unreadable.length ? [t('unreadable')] : []),
    // A start from the menu of a row, with nothing selected.
    ...(app.startError !== null && app.section === 'programs' && !picked.length ? [`${t('startFailed')} ${t(...startNote(app.startError))}`] : []),
    ...(app.folderFailed ? [t('folderFailed')] : []),
  ]);

  /** With only one, its name says more than a number. */
  const only = $derived(picked.length === 1 ? picked[0]!.name : null);
  const total = $derived.by(() => {
    const known = picked.flatMap((p) => p.sizeKb ?? []);
    if (!known.length) return t('sizeUnknown');
    if (only) return t('totalOne', { g: size(known[0]!) });
    return t(known.length < picked.length ? 'totalAtLeast' : 'total', { g: size(known.reduce((a, b) => a + b, 0)) });
  });

  function reportCrash() {
    app.report.begin(t('crashedNote'));
    app.open('report');
  }

  let aside: HTMLElement;
  const moment = $derived([app.shown, app.closing, app.space.cleaning, app.space.cleaned, app.history.list, app.report.whole, app.report.opened, app.report.number]);
  let before: unknown;
  // The button that was clicked is often gone with the next step. The focus then goes to the title.
  $effect(() => {
    const first = before === undefined;
    before = moment;
    if (first) return;
    void tick().then(() => document.activeElement === document.body && aside?.querySelector<HTMLElement>('h2')?.focus({ preventScroll: true }));
  });
</script>

<aside id="right" class={{ shop: app.section === 'managers' || app.section === 'packages' }} aria-label={t('whatToDo')} bind:this={aside} {@attach narrow && glass}>
  {#if app.shown}
    <RunView run={app.shown} />
  {:else if app.section === 'updates'}
    <UpdatesRight />
  {:else if app.section === 'space'}
    <SpaceRight />
  {:else if app.section === 'devices'}
    <DevicesRight />
  {:else if app.section === 'history'}
    <HistoryRight />
  {:else if app.section === 'managers'}
    <ManagersRight />
  {:else if app.section === 'packages'}
    <PackagesRight />
  {:else if app.section === 'report'}
    <ReportRight />
  {:else if picked.length}
    <div class="about">
      <h2 tabindex="-1" class={{ long: only && only.length > TITLE_ROOM }}>
        {#if only}<button class="named" data-tip={t('showInList')} onclick={() => (app.wanted = picked[0]!.id)}>{only}</button>{:else}{t('selected', { n: picked.length })}{/if}
      </h2>
      <p>{total}</p>
    </div>
    <Preview {picked} />
  {:else}
    <div class="about">
      <h2 tabindex="-1">{t('nothingSelected')}</h2>
      {#if app.selection.cleared}
        <p>{t('deselected', { n: app.selection.cleared })}</p>
        <div class="buttons"><button class="button" onclick={() => app.selection.undo()}>{t('undo')}</button></div>
      {:else}
        <p>{t('nothingSelectedHint')}</p>
      {/if}
    </div>
    <Reading />
  {/if}
  <div role="status" class="notes">
    {#each notes as note (note)}<p class="notice">{note}</p>{/each}
    {#if app.report.crashed}<p class="notice">{t('crashedNote')} <button class="link" onclick={reportCrash}>{t('reportThis')}</button></p>{/if}
  </div>
  {#if picked.length > 1 && !app.shown && app.section === 'programs'}
    <ul class="picked">
      {#each picked as program (program.id)}
        <li>
          <button class="find" data-tip={t('showInList')} onclick={() => (app.wanted = program.id)}>
            <Picture {program} size={20} /><span class="clip">{program.name}</span>
          </button>
          <button class="drop" aria-label={t('deselect', { x: program.name })} onclick={() => app.selection.toggle(program.id)}>
            <Glyph name="clear" />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</aside>
