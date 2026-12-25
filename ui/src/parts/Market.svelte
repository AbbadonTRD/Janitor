<script lang="ts">
  import { untrack } from 'svelte';
  import type { CatalogApp } from '../bridge/types.ts';
  import { join } from '../lib/format.ts';
  import { APP_GROUPS, GROUP_TEXT, matching, SETS } from '../lib/market.ts';
  import { market } from '../lib/market.svelte.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { describe } from '../texts/apps.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';
  import Mark from './Mark.svelte';

  let search: HTMLInputElement;
  let filters = $state(36);
  const query = $derived(market.query.trim());
  const apps = $derived(market.apps ?? []);
  /** Titled lists, one per group, or one for a search. */
  const lists = $derived.by((): { title: string; apps: CatalogApp[] }[] => {
    if (query) return [{ title: '', apps: matching(apps, query, describe) }];
    const groups = market.group === 'all' ? APP_GROUPS : [market.group];
    return groups.map((g) => ({ title: t(GROUP_TEXT[g]), apps: apps.filter((a) => a.group === g) }));
  });
  const sets = $derived(
    SETS.map(({ name, ids }) => ({ name, apps: ids.flatMap((id) => apps.find((a) => a.id === id) ?? []) })).map((s) => ({ ...s, open: s.apps.filter((a) => a.installed === null) })),
  );

  /** Everything in view, in order. */
  const shown = $derived([...lists.flatMap((l) => l.apps), ...(query ? market.found : [])]);
  const byId = (id: string) => shown.find((a) => a.id === id);
  const picker = new Picker();
  function pick(a: CatalogApp) {
    const reached = picker.reach(shown.map((x) => x.id), a.id);
    market.set(shown.filter((x) => reached.includes(x.id)), !market.has(a.id));
  }

  function items(id: string): MenuItem[] {
    const a = byId(id);
    if (!a) return [];
    const reason = app.taken.has(id) ? t('taken') : undefined;
    if (a.installed !== null) return there(a, reason);
    const chosen = market.has(id);
    const many = chosen && market.chosen.length > 1;
    const install = () => {
      if (!many) market.chosen = [a];
      void market.install();
    };
    return [{ label: many ? t('installSome', { n: market.chosen.length }) : t('installIt'), reason, run: install }, ...(reason ? [] : [{ label: t(chosen ? 'deselectIt' : 'select'), run: () => market.toggle(a) }])];
  }

  function there({ id, name }: CatalogApp, reason?: string): MenuItem[] {
    const update = app.updates.known.find((u) => u.id === id);
    // The catalog and Windows often use slightly different names, so it has to be clear which one is meant.
    const own = app.programs.filter((p) => p.name.toLowerCase().startsWith(name.toLowerCase()) && p.removal !== 'driveMissing');
    const program = own.find((p) => p.name.toLowerCase() === name.toLowerCase()) ?? (own.length === 1 ? own[0] : undefined);
    const search = () => {
      app.open('programs');
      app.group = 'all';
      app.filters = [];
      app.query = name;
    };
    return [
      ...(update ? [{ label: t('updateTo', { y: update.to }), reason, run: () => void app.update([id]) }] : []),
      program ? { label: t('remove'), reason, run: () => ((app.wanted = program.id), app.selection.clear(), app.previewRemove(program.id)) } : { label: t('findInPrograms'), run: search },
    ];
  }
  const menu = rowMenu({ items, label: (id) => t('menuOf', { x: byId(id)?.name ?? '' }), toggle: (id) => app.taken.has(id) || market.toggle(byId(id)!) });

  // What was installed or removed in the meantime shows when the page opens, after a run and when the list changes.
  // What it loads must not start it again.
  $effect(() => {
    void app.programs;
    if (!app.running || !market.apps) untrack(() => void market.load());
  });

  function key(e: KeyboardEvent) {
    // The menu has the keyboard for itself.
    if (app.menu) return;
    if (document.activeElement instanceof HTMLInputElement) return;
    const typed = e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey;
    if (e.ctrlKey && e.key === 'f') e.preventDefault();
    if (typed || (e.ctrlKey && e.key === 'f')) search.focus();
  }
</script>

{#snippet tile(a: CatalogApp)}
  {const line = $derived(describe(a.id) ?? a.publisher ?? a.id)}
  {#if a.installed !== null}
    <li class="tile there" data-id={a.id}>
      <Mark id={a.id} name={a.name} />
      <span class="words"><b class="clip">{a.name}</b><span class="small clip">{t('isInstalled')}</span></span>
      <Glyph name="check" />
    </li>
  {:else}
    {const chosen = $derived(market.has(a.id))}
    <li>
      <button class={['tile', { chosen }]} data-id={a.id} role="checkbox" aria-checked={chosen} aria-disabled={app.taken.has(a.id) || undefined} data-tip={app.taken.has(a.id) ? t('taken') : undefined} onclick={() => app.taken.has(a.id) || pick(a)}>
        <Mark id={a.id} name={a.name} />
        <span class="words"><b class="clip">{a.name}</b><span class="small">{line}</span></span>
        <Glyph name={chosen ? 'check' : 'plus'} />
      </button>
    </li>
  {/if}
{/snippet}

{#snippet heading(title: string, apps: CatalogApp[])}
  {const open = $derived(apps.filter((a) => a.installed === null))}
  {const all = $derived(open.every((a) => market.has(a.id)))}
  <div class="over">
    <h2>{title}</h2>
    {#if open.length > 1}<button class="link" onclick={() => market.set(open, !all)}>{t(all ? 'deselectAll' : 'selectAll')}</button>{/if}
  </div>
{/snippet}

<svelte:window onkeydown={key} onpointerdowncapture={picker.keys} onkeydowncapture={picker.keys} />

<h1 class="hidden">{t('install')}</h1>
<div class="market" style:--filters="{filters}px">
  <div class="head">
    <div class="bar">
      <div class="search">
        <input
          type="search"
          autocomplete="off"
          spellcheck="false"
          placeholder={t('appsHint')}
          aria-label={t('appsLabel')}
          bind:this={search}
          value={market.query}
          oninput={(e) => market.search(e.currentTarget.value)}
          onkeydown={(e) => e.key === 'Escape' && market.search('')}
        />
        {#if market.query}
          <button aria-label={t('clearSearch')} onclick={() => (market.search(''), search.focus())}><Glyph name="clear" /></button>
        {/if}
      </div>
    </div>
    <div class="filters" role="group" aria-label={t('appsLabel')} bind:offsetHeight={filters}>
      {#each ['all', ...APP_GROUPS] as const as group (group)}
        <button aria-pressed={!query && market.group === group} onclick={() => ((market.group = group), market.search(''))}>{t(group === 'all' ? 'allApps' : GROUP_TEXT[group])}</button>
      {/each}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" {...menu} tabindex="-1">
    {#if market.failed && !market.apps}
      <div class="empty">
        <p>{t('catalogFailed')}</p>
        <div class="buttons"><button class="button" onclick={() => market.load()}>{t('checkAgain')}</button></div>
      </div>
    {:else if !market.apps}
      <p class="empty" role="status">{t('catalogLoading')}</p>
    {:else}
      {#if market.failed}
        <div class="empty">
          <p>{t('noVersions')}</p>
          <div class="buttons"><button class="button" onclick={() => market.load()}>{t('checkAgain')}</button></div>
        </div>
      {/if}
      {#if !query && market.group === 'all'}
        <div class="over">
          <h2>{t('sets')}</h2>
          {#if !app.settings.installHelp}<button class="link" onclick={() => app.set('installHelp', true)}>{t('helpShow')}</button>{/if}
        </div>
        <p class="small">{t('setsHint')}</p>
        <ul class="sets">
          {#each sets as { name, apps: all, open } (name)}
            <!-- Names and pictures only of what the click adds. What is there already has a line of its own. -->
            {const there = $derived(all.filter((a) => a.installed !== null).map((a) => a.name))}
            {const adds = $derived(open.length ? open : all)}
            {const chosen = $derived(open.length > 0 && open.every((a) => market.has(a.id)))}
            <li>
              <button
                class={{ chosen, there: !open.length }}
                role="checkbox"
                aria-checked={chosen}
                aria-label={t('setOf', { x: t(name), L: join(all.map((a) => a.name)) })}
                aria-disabled={!open.length || undefined}
                onclick={() => !open.length || market.set(open, !chosen)}
              >
                <b>{t(name)}</b>
                <Glyph name={chosen || !open.length ? 'check' : 'plus'} />
                <span class="marks">{#each adds as a (a.id)}<Mark id={a.id} name={a.name} size={20} />{/each}</span>
                <span class="names">{adds.map((a) => a.name).join(', ')}</span>
                {#if !open.length}<span class="small">{t('setComplete')}</span>{:else if there.length}<span class="small">{t('alreadyHere', { L: join(there) })}</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      {#each lists as { title, apps: list } (title)}
        {#if list.length}
          {#if title}{@render heading(title, list)}{/if}
          <ul class="tiles">{#each list as a (a.id)}{@render tile(a)}{/each}</ul>
        {/if}
      {/each}
      {#if query}
        {#if market.found.length}
          {@render heading(t('wholeCatalog'), market.found)}
          <ul class="tiles">{#each market.found as a (a.id)}{@render tile(a)}{/each}</ul>
        {/if}
        <p class="empty" role="status">
          {#if market.searching}{t('searchingAll', { x: query })}
          {:else if market.searchFailed}{t('searchFailed')}
          {:else if !market.found.length && !lists[0]?.apps.length}{t('noAppFound', { x: query })}{/if}
        </p>
      {/if}
    {/if}
  </div>
</div>
