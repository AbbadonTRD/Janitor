<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import type { AppGroup, CatalogApp } from '../bridge/types.ts';
  import { bundle } from '../lib/bundle.svelte.ts';
  import { elsewhere } from '../lib/elsewhere.svelte.ts';
  import { count, join } from '../lib/format.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import { CHOICE, FIRST, free, GROUP_TEXT, installable, isSkill, matching, onGithub, SETS, SHELVES } from '../lib/market.ts';
  import { market } from '../lib/market.svelte.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { withOthers, type Offer } from '../lib/places.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { describe } from '../texts/apps.ts';
  import { t, type Key } from '../texts/index.svelte.ts';
  import Chips from './Chips.svelte';
  import Glyph from './Glyph.svelte';
  import Mark from './Mark.svelte';

  /** So many hits come at most, as in `app/src/packages.rs`. */
  const HITS = 120;
  /** So many of each package manager next to the others. */
  const EACH = 12;

  let search: HTMLInputElement;
  let filters = $state(36);
  const query = $derived(market.query.trim());
  const apps = $derived(market.apps ?? []);
  type Shelf = AppGroup | 'choice';
  /** Titled lists, one per shelf, or one for a search. */
  const lists = $derived.by((): { shelf: Shelf | null; apps: Offer[]; all: number; hint: Key | null }[] => {
    const list = (shelf: Shelf | null, all: Offer[], most = all.length, hint: Key | null = null) => ({ shelf, apps: all.slice(0, most), all: all.length, hint });
    if (query) return [list(null, wingetToo ? matching(apps, query, describe).map(withPlaces) : [])];
    if (market.group === 'whole') return [];
    const of = (g: AppGroup) => apps.filter((a) => a.group === g);
    if (market.group !== 'all' && market.group !== 'choice') return [list(market.group, of(market.group))];
    const choice = [list('choice', CHOICE.flatMap((id) => apps.find((a) => a.id === id) ?? []), CHOICE.length, 'choiceHint'), list('skills', of('skills'), each ? undefined : 0)];
    return market.group === 'choice' ? choice : [...choice, ...SHELVES.map((g) => list(g, of(g), FIRST))];
  });
  /** The skills are one collection. Whoever wants to choose among them opens it. */
  let each = $state(false);
  const skills = $derived(apps.filter(isSkill));
  /** A search for one of them by name finds it. Otherwise they stay together. */
  const asOne = $derived(query !== '' && (lists[0]?.apps.filter(isSkill).length ?? 0) > 3);
  /** Everything there is. The picked ones know more about themselves. */
  const whole = $derived(!query && market.group === 'whole' ? (market.whole?.apps ?? []).map((a) => apps.find((p) => p.id === a.id) ?? a) : []);
  const sets = $derived(
    SETS.map(({ name, ids }) => ({ name, apps: ids.flatMap((id) => apps.find((a) => a.id === id) ?? []) })),
  );

  /** During a search the package managers stand where the groups are. */
  const only = $derived(elsewhere.places.some((p) => p.key === elsewhere.only) || elsewhere.only === 'winget' ? elsewhere.only : 'all');
  const wingetToo = $derived(only === 'all' || only === 'winget');
  const withPlaces = (a: CatalogApp): Offer => (only === 'all' ? withOthers(a, elsewhere.found) : a);
  const found = $derived(query && wingetToo ? market.found.map(withPlaces) : []);
  const chips = $derived.by(() => {
    if (query.length < 2 || !elsewhere.places.length) return null;
    const all = [
      { key: 'winget', name: 'winget', count: matching(apps, query, describe).length + market.found.length },
      ...elsewhere.places.map(({ key }) => ({ key, name: nameOf(key), count: elsewhere.found[key]?.length ?? null })),
    ];
    return [{ key: 'all', name: t('everywhere'), count: all.reduce((n, c) => n + (c.count ?? 0), 0) }, ...all];
  });
  /** One list for each package manager that found something, without what stands above already. */
  const further = $derived.by((): { key: string; name: string; offers: Offer[]; all: number }[] => {
    if (!query) return [];
    const above = new Set([...(lists[0]?.apps ?? []), ...found].flatMap((a) => a.others?.map((o) => o.id) ?? []));
    return Object.entries(elsewhere.found).flatMap(([key, some]) => {
      const all = some.filter((o) => !above.has(o.id));
      if (!all.length || (only !== 'all' && only !== key)) return [];
      const name = elsewhere.places.find((p) => p.key === key)!.parts.map(nameOf).join(', ');
      return [{ key, name, offers: only === 'all' ? all.slice(0, EACH) : all, all: all.length }];
    });
  });

  /** Everything in view, in order. Developer's Choice shows some a second time, so the place counts and not the app. */
  const shown = $derived.by((): { a: Offer; place: string }[] => [...lists.flatMap((l) => l.apps.filter((a) => !(asOne && isSkill(a))).map((a) => ({ a, place: `${l.shelf}/${a.id}` }))), ...(query ? [...found, ...further.flatMap((f) => f.offers)] : whole).map((a) => ({ a, place: `/${a.id}` }))]);
  const byId = (id: string) => shown.find((x) => x.a.id === id)?.a;
  let rows: HTMLElement;
  const top = () => rows.scrollTo(0, 0);
  const picker = new Picker();
  function pick(a: Offer, place: string) {
    const reached = picker.reach(shown.map((x) => x.place), place);
    market.set(shown.filter((x) => reached.includes(x.place)).map((x) => x.a), !market.takes(a));
  }

  function items(id: string): MenuItem[] {
    const a = byId(id);
    if (!a) return [];
    const reason = app.taken.has(id) ? t('taken') : undefined;
    const page = a.extra || a.hit ? [{ label: t(onGithub(a) ? 'onGithub' : 'homepage'), run: () => look(a) }] : [];
    if (a.group === 'skills' && !free(a)) return page;
    if (a.hit && a.installed !== null) return [...(managerOf(id) === 'store' ? [] : [{ label: t('removePackages', { n: 1 }), reason, run: () => void app.uninstall([id]) }]), ...page];
    if (a.installed !== null) return [...there(a, reason), ...page];
    if (!free(a)) return page;
    const chosen = market.takes(a);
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
  /** Below the button and flush with its right edge. */
  function files(e: MouseEvent & { currentTarget: HTMLElement }) {
    const from = e.currentTarget;
    const { right, bottom } = from.getBoundingClientRect();
    const ids = market.chosen.map((c) => c.id);
    const save = (some: string[]) => () => void bundle.save(some, t('listName'));
    const reason = bundle.saving ? t('listSaving') : undefined;
    const items = () => [
      { label: t('openList'), run: () => bundle.choose() },
      { label: t('saveList'), reason, run: save([]) },
      ...(ids.length ? [{ label: t('saveChosen', { n: ids.length }), reason, run: save(ids) }] : []),
    ];
    // Without a pointer it came from the keyboard.
    app.menu = { label: t('appList'), items, x: right, y: bottom + 4, ends: true, from: () => from, keys: e.detail === 0 };
  }
  const menu = rowMenu({ items, label: (id) => t('menuOf', { x: byId(id)?.name ?? '' }), toggle: (id) => app.taken.has(id) || market.toggle(byId(id)!) });

  // What was installed or removed in the meantime shows when the page opens, after a run and when the list changes.
  // What it loads must not start it again.
  $effect(() => {
    void app.programs;
    if (!app.running || !market.apps) untrack(() => void market.load());
  });

  // A search only asks the package managers Janitor knows, so this does not wait for the list of programs either.
  $effect(() =>
    untrack(() => {
      if (!app.managers.rows) void app.managers.check();
    }),
  );
  $effect(() => {
    void elsewhere.places;
    untrack(() => elsewhere.catchUp());
  });

  let listButton = $state<HTMLButtonElement>();
  // Back from an open list, the keyboard goes on where it was.
  onMount(() => {
    if (bundle.moved) listButton?.focus({ preventScroll: true });
    bundle.moved = false;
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

{#snippet tile(a: Offer, shelf: Shelf | null | '' = '')}
  {const about = $derived(a.hit ? a.hit.text || a.publisher || a.name : (describe(a.id) ?? a.publisher ?? a.id))}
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
      <button class="tile" data-id={a.id} data-tip={t(!onGithub(a) ? 'inBrowser' : a.extra?.commands.length ? 'onGithub' : 'ownSetup')} onclick={() => look(a)}>
        <Mark id={a.id} name={a.name} />
        <span class="words"><b class="clip">{a.name}</b><span class="small">{line}</span></span>
        <Glyph name="out" />
      </button>
    </li>
  {:else}
    {const chosen = $derived(market.takes(a))}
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
  {const all = $derived(open.every((a) => market.takes(a)))}
  <div class="over">
    <h2>{t(shelf === 'choice' ? 'groupChoice' : GROUP_TEXT[shelf])}</h2>
    {#if total > apps.length}<button class="link" onclick={() => ((market.group = shelf), top())}>{t('showAll', { n: total })}</button>
    {:else if open.length > 1}<button class="link" onclick={() => market.set(open, !all)}>{t(all ? 'deselectAll' : 'selectAll')}</button>{/if}
  </div>
{/snippet}

{#snippet collection(name: Key, all: CatalogApp[], hint: Key)}
  <!-- Names and pictures only of what the click adds. What is there already has a line of its own. -->
  {const open = $derived(all.filter(free))}
  {const there = $derived(all.filter((a) => a.installed !== null).map((a) => a.name))}
  {const adds = $derived(open.length ? open : all)}
  {const chosen = $derived(open.length > 0 && open.every((a) => market.takes(a)))}
  {const complete = $derived(there.length === all.length)}
  <li>
    <button
      class={{ chosen, there: complete }}
      role="checkbox"
      aria-checked={chosen}
      aria-label={t('setOf', { x: t(name), L: join(all.map((a) => a.name)) })}
      aria-disabled={!open.length || undefined}
      onclick={() => !open.length || market.set(open, !chosen)}
    >
      <b>{t(name)}</b>
      {#if open.length || complete}<Glyph name={chosen || complete ? 'check' : 'plus'} />{/if}
      <span class="marks">{#each adds as a (a.id)}<Mark id={a.id} name={a.name} size={20} />{/each}</span>
      <!-- One line each in every tile, so that all of them end at the same height. The mouse shows the rest. -->
      {const names = $derived(adds.map((a) => a.name).join(', '))}
      {const rest = $derived(complete ? t('setComplete') : there.length && open.length ? t('alreadyHere', { L: there.join(', ') }) : t(hint))}
      <span class="names clip" data-tip={names} data-tip-cut>{names}</span>
      <span class="small clip" data-tip={rest} data-tip-cut>{rest}</span>
    </button>
  </li>
{/snippet}

{#snippet together()}
  <ul class="sets one">{@render collection('groupSkills', installable(skills), skills.some((a) => a.extra?.can) ? 'skillsHint' : 'skillsMissing')}</ul>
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
      <button class="button" aria-haspopup="menu" bind:this={listButton} onclick={files}>{t('appList')}</button>
    </div>
    <div bind:offsetHeight={filters}>
      {#if chips}<Chips label={t('source')} options={chips} value={only} pick={(key) => ((elsewhere.only = key), top())} />
      {:else}
        <div class="filters" role="group" aria-label={t('appsLabel')}>
          {#each ['all', 'choice', ...SHELVES, 'whole'] as const as group (group)}
            <button aria-pressed={!query && market.group === group} onclick={() => ((market.group = group), market.search(''), top())}>{t(group === 'all' ? 'allApps' : group === 'choice' ? 'groupChoice' : group === 'whole' ? 'whole' : GROUP_TEXT[group])}</button>
          {/each}
        </div>
      {/if}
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
          {#each sets as { name, apps: all } (name)}{@render collection(name, all, 'noneHere')}{/each}
        </ul>
      {/if}
      {#each lists as { shelf, apps: list, all, hint } (shelf)}
        {#if shelf === 'skills'}
          {#if all}
            {@render together()}
            <button class="link each" aria-expanded={each} onclick={() => (each = !each)}>{t(each ? 'skillsHide' : 'skillsShow', { n: all })}</button>
            {#if each}<ul class="tiles">{#each list as a (a.id)}{@render tile(a, shelf)}{/each}</ul>{/if}
          {/if}
        {:else if list.length}
          {#if shelf}{@render heading(shelf, list, all)}{/if}
          {#if hint}<p class="small">{t(hint)}</p>{/if}
          {#if asOne}{@render together()}{/if}
          <ul class="tiles">{#each list as a (a.id)}{#if !(asOne && isSkill(a))}{@render tile(a, shelf)}{/if}{/each}</ul>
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
        {#if found.length}
          <div class="over"><h2>{t('wholeCatalog')}</h2></div>
          {#if market.hits > HITS}<p class="small">{t('bestHits', { x: HITS, y: count(market.hits) })}</p>{/if}
          <ul class="tiles">{#each found as a (a.id)}{@render tile(a)}{/each}</ul>
        {/if}
        {#each further as { key, name, offers, all } (key)}
          <div class="over">
            <h2>{name}</h2>
            {#if all > offers.length}<button class="link" onclick={() => ((elsewhere.only = key), top())}>{t('showAll', { n: all })}</button>{/if}
          </div>
          {#if key === 'store'}<p class="small">{t('storeRegion')}</p>{/if}
          <ul class="tiles">{#each offers as a (a.id)}{@render tile(a)}{/each}</ul>
        {/each}
        {const asked = $derived(elsewhere.searching.filter((key) => only === 'all' || only === key))}
        {const silent = $derived(elsewhere.silent.filter((key) => only === 'all' || only === key))}
        <p class="empty" role="status">
          {#if market.searching && wingetToo}{t('searchingAll', { x: query })}
          {:else if asked.length}{t('searchingAt', { L: join(asked.map(nameOf)) })}
          {:else}
            {#if market.searchFailed && wingetToo}{t('searchFailed')}
            {:else if !app.managers.rows && !app.managers.failed}{t('managersLoading')}
            {:else if !silent.length && !found.length && !further.length && !lists[0]?.apps.length}{t('noAppFound', { x: query })}{/if}
            {#if silent.length}
              {t('withoutAnswer', { L: join(silent.map(nameOf)) })}
              <button class="link" onclick={() => elsewhere.again()}>{t('tryAgain')}</button>
            {/if}
          {/if}
        </p>
      {/if}
    {/if}
  </div>
</div>
