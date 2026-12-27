<script lang="ts">
  import type { ManagerPackage } from '../bridge/types.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Chips from './Chips.svelte';
  import Mark from './Mark.svelte';

  const { managers } = app;
  const of = (p: ManagerPackage) => managerOf(p.id) ?? '';
  const sources = $derived([...Map.groupBy(managers.packages, of)].map(([key, all]) => ({ key, name: nameOf(key), count: all.length })));
  /** Its manager may have been switched off in the meantime. */
  const source = $derived(sources.some((s) => s.key === managers.source) ? managers.source : 'all');
  const list = $derived(managers.packages.filter((p) => source === 'all' || of(p) === source));
  const free = $derived(list.filter((p) => !app.taken.has(p.id)));
  const byId = (id: string) => managers.packages.find((p) => p.id === id);
  let chips = $state(36);

  const picker = new Picker();
  function pick(p: ManagerPackage) {
    const on = !managers.picked.has(p.id);
    const reached = picker.reach(list.map((x) => x.id), p.id);
    managers.pick(free.filter((x) => reached.includes(x.id)).map((x) => x.id), on);
  }

  function items(id: string): MenuItem[] {
    if (!byId(id)) return [];
    const reason = app.taken.has(id) ? t('taken') : undefined;
    const picked = managers.picked.has(id);
    const ids = picked ? managers.chosen.map((p) => p.id) : [id];
    return [
      { label: t('removePackages', { n: ids.length }), reason, run: () => void app.uninstall(ids) },
      ...(reason ? [] : [{ label: t(picked ? 'deselectIt' : 'select'), run: () => managers.pick([id], !picked) }]),
    ];
  }
  const menu = rowMenu({
    items,
    label: (id) => t('menuOf', { x: byId(id)?.name ?? '' }),
    toggle: (id) => app.taken.has(id) || managers.pick([id], !managers.picked.has(id)),
  });
</script>

<svelte:window onpointerdowncapture={picker.keys} onkeydowncapture={picker.keys} />

<div class={['table page', { chips: sources.length > 1 }]} style:--chips="{chips}px" style:--columns="minmax(0, 10fr) minmax(0, 5fr) minmax(0, 5fr)">
  <div class="head">
    <div class="bar">
      <h1>{t('packages')}</h1>
      <p class="small clip">{t('packagesLine')}</p>
      {#if free.some((p) => !managers.picked.has(p.id))}<button class="button" onclick={() => managers.pick(free.map((p) => p.id), true)}>{t('selectAll')}</button>{/if}
      {#if managers.chosen.length}<button class="button" onclick={() => managers.picked.clear()}>{t('deselectAll')}</button>{/if}
    </div>
    {#if sources.length > 1}
      <div bind:offsetHeight={chips}><Chips label={t('source')} options={[{ key: 'all', name: t('allApps'), count: managers.packages.length }, ...sources]} value={source} pick={(key) => (managers.source = key)} /></div>
    {/if}
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" {...menu} tabindex="-1">
    {#each list as p (p.id)}
      {const locked = $derived(app.taken.has(p.id))}
      {const selected = $derived(managers.picked.has(p.id))}
      <label class={['line', { selected, locked }]} data-id={p.id}>
        <span class="who">
          <input type="checkbox" checked={selected} aria-disabled={locked || undefined} data-tip={locked ? t('taken') : undefined} onclick={(e) => (locked ? e.preventDefault() : pick(p))} />
          <Mark id={p.id} name={p.name} size={22} />
          <b class="clip" data-tip={p.name} data-tip-cut>{p.name}</b>
        </span>
        <span class="clip num small" data-tip={p.version} data-tip-cut>{p.version}</span>
        <span class="clip small">{nameOf(of(p))}</span>
      </label>
    {:else}
      <p class="empty">{t(managers.reading.length ? 'managersLoading' : 'emptyGroup')}</p>
    {/each}
  </div>
</div>
