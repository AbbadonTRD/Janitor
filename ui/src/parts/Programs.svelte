<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { ALIGNS, SORT_FIELDS, type Program, type SortField } from '../bridge/types.ts';
  import { date, size } from '../lib/format.ts';
  import { filtered } from '../lib/filters.ts';
  import { matches, view } from '../lib/list.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { columnWidths, dragColumn, fitColumn, type Columns } from '../lib/widths.ts';
  import { language, t } from '../texts/index.svelte.ts';
  import Filters from './Filters.svelte';
  import Glyph from './Glyph.svelte';
  import AlignSwitch from './AlignSwitch.svelte';
  import Line from './Line.svelte';
  import Search from './Search.svelte';
  import Separator from './Separator.svelte';

  const PAGE = 10;
  /** Space left and right of the text in a row. */
  const PADDING = 40;

  let list: HTMLElement;
  let width = $state(0);
  let search: Search;
  /** Row that Tab stops at and where a range with Shift begins. */
  let current = $state<string | null>(null);
  let flash = $state<string | null>(null);

  const rows = $derived(view(filtered(app.programs, app.filters, app), { query: app.query, group: app.group, sort: app.settings.sort }, language()));
  const stop = $derived(rows.some((p) => p.id === current) ? current : (rows[0]?.id ?? null));
  const sort = $derived(app.settings.sort);
  const query = $derived(app.query.trim());
  const selectable = $derived(rows.filter((p) => p.removal !== 'driveMissing').map((p) => p.id));
  const allSelected = $derived(selectable.length > 0 && selectable.every((id) => app.selection.has(id)));
  const elsewhere = $derived(query && rows.length === 0 && app.group !== 'all' ? matches(filtered(app.programs, app.filters, app), query) : 0);

  const line = (id: string | null) => (id === null ? null : list.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`));
  const checkbox = (id: string | null) => line(id)?.querySelector('input') ?? null;

  // Fresh data from Windows must not move what the person is looking at.
  $effect.pre(() => {
    void app.programs;
    untrack(hold);
  });
  let before = app.programs;
  function hold() {
    if (!list || before === app.programs) return;
    const old = new Map(before.map((p) => [p.id, p]));
    before = app.programs;
    const same = new Set(app.programs.filter((p) => old.get(p.id) === p).map((p) => p.id));
    const edge = list.getBoundingClientRect().top + parseFloat(getComputedStyle(list).paddingTop);
    const lines = [...list.querySelectorAll<HTMLElement>('.line')];
    const focused = document.activeElement?.closest<HTMLElement>('.line') ?? null;
    const at = focused ? lines.indexOf(focused) : -1;
    // The row under the pointer or with the focus counts most, then the first one in view.
    const visible = lines.filter((l) => l.getBoundingClientRect().bottom > edge && l.getBoundingClientRect().top < innerHeight);
    const steady = [visible.find((l) => l.matches(':hover')), at < 0 ? undefined : visible.find((l) => l === focused), ...(list.scrollTop > 0 ? visible : [])];
    const anchor = steady.find((l) => l && same.has(l.dataset.id!));
    const top = anchor?.getBoundingClientRect().top;
    void tick().then(() => {
      if (anchor && top !== undefined) list.scrollTop += anchor.getBoundingClientRect().top - top;
      if (at < 0) return;
      const again = checkbox(focused!.dataset.id!) ?? list.querySelectorAll('input')[Math.min(at, rows.length - 1)];
      if (again !== document.activeElement) again?.focus({ preventScroll: true });
    });
  }

  // Another question starts at the top again.
  $effect(() => {
    void [query, app.group, app.filters, sort];
    list.scrollTop = 0;
  });

  $effect(() => {
    if (app.wanted !== null) untrack(() => void show(app.wanted!));
  });
  async function show(id: string) {
    app.wanted = null;
    if (!rows.some((p) => p.id === id)) {
      app.group = 'all';
      app.query = '';
      app.filters = [];
    }
    flash = null;
    await tick();
    flash = id;
    line(id)?.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth' });
  }

  const picker = new Picker();
  const pick = (id: string) => app.selection.set(picker.reach(rows.map((p) => p.id), id), !app.selection.has(id));

  function sortBy(field: SortField) {
    app.set('sort', { field, ascending: sort.field === field ? !sort.ascending : field === 'name' });
  }

  /** Widths while the pointer still holds a line. */
  /** How high the line with the filters is. */
  let tools = $state(36);
  let held = $state.raw<number[] | null>(null);
  let grabbed: Columns | null = null;
  const columns = $derived(columnWidths(width - PADDING, held ?? app.settings.columns));
  const template = $derived(columns.widths.flatMap((w, i) => (columns.hidden.has(i) ? [] : i ? `${w}px` : 'minmax(0, 1fr)')).join(' '));

  function moveLine(i: number, dx: number, last: boolean) {
    grabbed ??= columns;
    held = dragColumn(grabbed, i, dx);
    if (!last) return;
    app.set('columns', held);
    held = grabbed = null;
  }

  /** What each column shows, with its font size and what stands before the text. */
  const TEXT: [(p: Program) => string, number, number][] = [
    [(p) => (app.memory[p.id] === undefined ? p.name : `${p.name}    ${t('ram', { g: size(app.memory[p.id]!) })}`), 14, 68],
    [(p) => p.version ?? '', 13, 0],
    [(p) => size(p.sizeKb), 14, 0],
    [(p) => date(p.installed), 13, 0],
    [(p) => t(p.removal), 13, 0],
  ];
  function fit(i: number) {
    const pen = document.createElement('canvas').getContext('2d')!;
    const [text, px, before] = TEXT[i]!;
    const measure = (s: string, font: string) => ((pen.font = `${font} ${getComputedStyle(list).fontFamily}`), pen.measureText(s).width);
    // The arrow of the sorted column needs room too.
    const widest = rows.reduce((max, p) => Math.max(max, measure(text(p), `${px}px`) + before), measure(t(SORT_FIELDS[i]!), '600 13px') + 14);
    app.set('columns', fitColumn(columns, i, Math.ceil(widest) + 4));
  }

  function go(index: number) {
    const id = rows[Math.min(Math.max(index, 0), rows.length - 1)]?.id ?? null;
    checkbox(id)?.focus({ preventScroll: true });
    line(id)?.scrollIntoView({ block: 'nearest' });
  }

  function items(id: string): MenuItem[] {
    const program = app.programs.find((p) => p.id === id);
    if (!program) return [];
    const { location, removal } = program;
    const selected = app.selection.has(id);
    const reason = app.taken.has(id) ? t('taken') : removal === 'driveMissing' ? t('driveMissing') : undefined;
    const many = selected && app.selection.list.length > 1;
    return [
      { label: many ? t('removeSome', { n: app.selection.list.length }) : t('remove'), reason, run: () => app.previewRemove(id) },
      ...(removal === 'driveMissing' ? [] : [updateEntry(id)]),
      ...(location && removal !== 'driveMissing' ? [{ label: t('openFolder'), run: () => void app.openFolder(id) }] : []),
      ...(reason ? [] : [{ label: t(selected ? 'deselectIt' : 'select'), run: () => app.selection.toggle(id) }]),
    ];
  }

  function updateEntry(id: string): MenuItem {
    const update = app.updates.known.find((u) => u.program === id);
    if (update) return { label: t('updateTo', { y: update.to }), reason: app.taken.has(id) ? t('taken') : undefined, run: () => void app.update([update.id]) };
    return {
      label: t('checkUpdates'),
      run: () => {
        app.open('updates');
        void app.updates.check();
      },
    };
  }

  const menu = rowMenu({
    items,
    label: (id) => t('menuOf', { x: app.programs.find((p) => p.id === id)?.name ?? '' }),
    toggle: (id) => app.taken.has(id) || app.selection.toggle(id),
  });

  function key(e: KeyboardEvent) {
    // The menu has the keyboard for itself.
    if (app.menu) return;
    const active = document.activeElement;
    const typing = active instanceof HTMLInputElement && active.type !== 'checkbox';
    const id = active?.closest<HTMLElement>('.rows .line')?.dataset.id;
    const at = id === undefined ? -1 : rows.findIndex((p) => p.id === id);
    if (e.key === 'f' && e.ctrlKey) {
      e.preventDefault();
      search.focus();
    } else if (e.ctrlKey || e.altKey || e.metaKey) {
      return;
    } else if (at >= 0) {
      const next = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1, PageDown: at + PAGE, PageUp: at - PAGE }[e.key];
      if (next !== undefined) {
        e.preventDefault();
        if (next < 0 && e.key === 'ArrowUp') search.focus();
        else go(next);
      } else if (e.key.length === 1 && e.key !== ' ') search.focus();
    } else if (typing) {
      if (e.key === 'ArrowDown' && active.type === 'search' && rows.length) {
        e.preventDefault();
        go(0);
      }
    } else if (e.key.length === 1 && e.key !== ' ') search.focus(); // Just start typing
  }
</script>
<svelte:window onkeydown={key} onpointerdowncapture={picker.keys} onkeydowncapture={picker.keys} />

<h1 class="hidden">{t(app.group)}</h1>
<div class="table" style:--tools="{tools}px" style:--columns={template} data-hidden={[...columns.hidden].join(' ')} data-align={app.settings.align} style:--at={ALIGNS.indexOf(app.settings.align) / 2}>
  <div class="head">
    <div class="bar">
      <Search bind:this={search} count={rows.length} />
      {#if selectable.length}
        <button class="button" onclick={() => app.selection.set(selectable, !allSelected)}>{t(allSelected ? 'deselectAll' : 'selectAll')}</button>
      {/if}
    </div>
    <div class="tools" bind:offsetHeight={tools}><Filters /><AlignSwitch /></div>
    <div class="line titles">
      {#each SORT_FIELDS as field, i (field)}
        <span class={{ cell: i > 0 }}>
          <button aria-pressed={sort.field === field} onclick={() => sortBy(field)}>
            {t(field)}{#if sort.field === field}<Glyph name={sort.ascending ? 'up' : 'down'} />{/if}
          </button>
          {#if i < SORT_FIELDS.length - 1}
            <Separator class="grip" label={t('widthOf', { x: t(field) })} value={columns.widths[i]!} step={8} move={(dx, last) => moveLine(i, dx, last)} fit={() => fit(i)} />
          {/if}
        </span>
      {/each}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" {...menu} bind:this={list} bind:clientWidth={width} tabindex="-1">
    {#each rows as program (program.id)}
      <Line {program} memory={app.memory[program.id]} selected={app.selection.has(program.id)} current={program.id === stop} flash={program.id === flash} locked={app.taken.has(program.id)} {pick} enter={(id) => (current = id)} />
    {:else}
      <div class="empty">
        <p>
          {#if elsewhere && app.group !== 'all'}{t('nothingInGroup', { g: t(app.group), x: query })}
          {:else if app.filters.length}{t('nothingFiltered')}
          {:else if query}{t('nothingFound', { x: query })}
          {:else}{t('emptyGroup')}{/if}
        </p>
        {#if query || app.filters.length}
          <div class="buttons">
            {#if elsewhere}
              <button class="button main" onclick={() => (app.group = 'all')}>{t('matchesInAll', { n: elsewhere })}</button>
            {/if}
            {#if app.filters.length}<button class="button" onclick={() => ((app.filters = []), search.focus())}>{t('clearFilters')}</button>{/if}
            {#if query}<button class="button" onclick={() => ((app.query = ''), search.focus())}>{t('clearSearch')}</button>{/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>
