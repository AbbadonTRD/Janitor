<script lang="ts">
  import { untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import type { AppGroup, CatalogApp } from '../bridge/types.ts';
  import { count, join } from '../lib/format.ts';
  import { CHOICE, FIRST, free, GROUP_TEXT, matching, onGithub, SETS, SHELVES } from '../lib/market.ts';
  import { market } from '../lib/market.svelte.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { describe } from '../texts/apps.ts';
  import { t, type Key } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';
  import Mark from './Mark.svelte';

  /** So many hits come at most, as in `app/src/packages.rs`. */
  const HITS = 120;

  let search: HTMLInputElement;
  let filters = $state(36);
  const query = $derived(market.query.trim());
  const apps = $derived(market.apps ?? []);
  type Shelf = AppGroup | 'choice';
  /** Titled lists, one per shelf, or one for a search. */
  const lists = $derived.by((): { shelf: Shelf | null; apps: CatalogApp[]; all: number; hint: Key | null }[] => {
    const list = (shelf: Shelf | null, all: CatalogApp[], most = all.length, hint: Key | null = null) => ({ shelf, apps: all.slice(0, most), all: all.length, hint });
    if (query) return [list(null, matching(apps, query, describe))];
    if (market.group === 'whole') return [];
    const of = (g: AppGroup) => apps.filter((a) => a.group === g);
    const [choice, skills] = [CHOICE.flatMap((id) => apps.find((a) => a.id === id) ?? []), of('skills')];
    if (market.group === 'all') return [list('choice', [...choice, ...skills], FIRST, 'choiceHint'), ...SHELVES.map((g) => list(g, of(g), FIRST))];
    if (market.group !== 'choice') return [list(market.group, of(market.group))];
    return [list('choice', choice, choice.length, 'choiceHint'), list('skills', skills, skills.length, skills.some((a) => a.extra?.can) ? 'skillsHint' : 'skillsMissing')];
  });
  /** Everything there is. The picked ones know more about themselves. */
  const whole = $derived(!query && market.group === 'whole' ? (market.whole?.apps ?? []).map((a) => apps.find((p) => p.id === a.id) ?? a) : []);
  const sets = $derived(
    SETS.map(({ name, ids }) => ({ name, apps: ids.flatMap((id) => apps.find((a) => a.id === id) ?? []) })).map((s) => ({ ...s, open: s.apps.filter(free) })),
  );

  /** Everything in view, in order. Developer's Choice shows some a second time, so the place counts and not the app. */
  const shown = $derived([...lists.flatMap((l) => l.apps.map((a) => ({ a, place: `${l.shelf}/${a.id}` }))), ...(query ? market.found : whole).map((a) => ({ a, place: `/${a.id}` }))]);
  const byId = (id: string) => shown.find((x) => x.a.id === id)?.a;
  let rows: HTMLElement;
  const top = () => rows.scrollTo(0, 0);
  const picker = new Picker();
  function pick(a: CatalogApp, place: string) {
    const reached = picker.reach(shown.map((x) => x.place), place);
    market.set(shown.filter((x) => reached.includes(x.place)).map((x) => x.a), !market.has(a.id));
  }

  function items(id: string): MenuItem[] {
    const a = byId(id);
    if (!a) return [];
    const reason = app.taken.has(id) ? t('taken') : undefined;
    const page = a.extra ? [{ label: t(onGithub(a) ? 'onGithub' : 'homepage'), run: () => look(a) }] : [];
    if (a.group === 'skills' && !free(a)) return page;
    if (a.installed !== null) return [...there(a, reason), ...page];
    if (!free(a)) return page;
    const chosen = market.has(id);
    const many = chosen && market.chosen.length > 1;
    const install = () => {
      if (!many) market.wanted = [a];
      void market.install();
    };
    return [{ label: many ? t('installSome', { n: market.chosen.length }) : t('installIt'), reason, run: install }, ...(reason ? [] : [{ label: t(chosen ? 'deselectIt' : 'select'), run: () => market.toggle(a) }]), ...page];
  }
  const look = (a: CatalogApp) => void bridge.openHomepage(a.id).catch(console.error);

  /** Loads the next part before the person gets there. */
  function near(e: HTMLElement) {
    const watch = new IntersectionObserver((seen) => seen.some((s) => s.isIntersecting) && void market.more(), { root: e.closest('.rows'), rootMargin: '900px' });
    watch.observe(e);
    return () => watch.disconnect();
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

{#snippet tile(a: CatalogApp, shelf: Shelf | null | '' = '')}
  {const about = $derived(describe(a.id) ?? a.publisher ?? a.id)}
  <!-- Among apps it has to say what it is. -->
  {const line = $derived(a.group === 'skills' && shelf !== 'skills' ? t('skillLine', { x: about }) : about)}
  {#if a.installed !== null}
    <li class="tile there" data-id={a.id}>
      <Mark id={a.id} name={a.name} program={a.program} />
      <span class="words"><b class="clip">{a.name}</b><span class="small clip">{t('isInstalled')}</span></span>
      <Glyph name="check" />
    </li>
  {:else if !free(a)}
    <li>
      <button class="tile" data-id={a.id} data-tip={t(a.extra?.commands.length ? 'onGithub' : 'ownSetup')} onclick={() => look(a)}>
        <Mark id={a.id} name={a.name} />
        <span class="words"><b class="clip">{a.name}</b><span class="small">{line}</span></span>
        <Glyph name="out" />
      </button>
    </li>
  {:else}
    {const chosen = $derived(market.has(a.id))}
    <li>
      <button class={['tile', { chosen }]} data-id={a.id} role="checkbox" aria-checked={chosen} aria-disabled={app.taken.has(a.id) || undefined} data-tip={app.taken.has(a.id) ? t('taken') : undefined} onclick={() => app.taken.has(a.id) || pick(a, `${shelf}/${a.id}`)}>
        <Mark id={a.id} name={a.name} />
        <span class="words"><b class="clip">{a.name}</b><span class="small">{line}</span></span>
        <Glyph name={chosen ? 'check' : 'plus'} />
      </button>
    </li>
  {/if}
{/snippet}

{#snippet heading(shelf: Shelf, apps: CatalogApp[], total: number)}
  {const open = $derived(apps.filter(free))}
  {const all = $derived(open.every((a) => market.has(a.id)))}
  <div class="over">
    <h2>{t(shelf === 'choice' ? 'groupChoice' : GROUP_TEXT[shelf])}</h2>
    {#if total > apps.length}<button class="link" onclick={() => ((market.group = shelf), top())}>{t('showAll', { n: total })}</button>
    {:else if shelf !== 'skills' && open.length > 1}<button class="link" onclick={() => market.set(open, !all)}>{t(all ? 'deselectAll' : 'selectAll')}</button>{/if}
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
          placeholder={market.size < 1000 ? t('appsHint') : t('appsOver', { x: count(market.size - (market.size % 1000)) })}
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
      {#each ['all', 'choice', ...SHELVES, 'whole'] as const as group (group)}
        <button aria-pressed={!query && market.group === group} onclick={() => ((market.group = group), market.search(''), top())}>{t(group === 'all' ? 'allApps' : group === 'choice' ? 'groupChoice' : group === 'whole' ? 'whole' : GROUP_TEXT[group])}</button>
      {/each}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" bind:this={rows} {...menu} tabindex="-1">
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
                <!-- One line each in every tile, so that all of them end at the same height. The mouse shows the rest. -->
                {const names = $derived(adds.map((a) => a.name).join(', '))}
                {const rest = $derived(!open.length ? t('setComplete') : there.length ? t('alreadyHere', { L: there.join(', ') }) : t('noneHere'))}
                <span class="names clip" data-tip={names} data-tip-cut>{names}</span>
                <span class="small clip" data-tip={rest} data-tip-cut>{rest}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      {#each lists as { shelf, apps: list, all, hint } (shelf)}
        {#if list.length}
          {#if shelf}{@render heading(shelf, list, all)}{/if}
          {#if hint}<p class="small">{t(hint)}</p>{/if}
          <ul class="tiles">{#each list as a (a.id)}{@render tile(a, shelf)}{/each}</ul>
        {/if}
      {/each}
      {#if !query && market.group === 'whole'}
        {#if market.whole}
          <div class="over"><h2>{t('wholeCount', { x: count(market.whole.total) })}</h2></div>
          <p class="small">{t('wholeHint')}</p>
          <ul class="tiles long">{#each whole as a (a.id)}{@render tile(a)}{/each}</ul>
        {/if}
        {#if market.wholeFailed}
          <div class="empty">
            <p>{t('searchFailed')}</p>
            <div class="buttons"><button class="button" onclick={() => market.more()}>{t('checkAgain')}</button></div>
          </div>
        {:else if !market.whole || market.whole.apps.length < market.whole.total}
          {#key market.whole?.apps.length}<p class="empty" role="status" {@attach near}>{t('catalogLoading')}</p>{/key}
        {/if}
      {/if}
      {#if query}
        {#if market.found.length}
          <div class="over"><h2>{t('wholeCatalog')}</h2></div>
          {#if market.hits > HITS}<p class="small">{t('bestHits', { x: HITS, y: count(market.hits) })}</p>{/if}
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
