<script lang="ts">
  import type { Update } from '../bridge/types.ts';
  import { join, time } from '../lib/format.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t, type Key } from '../texts/index.svelte.ts';
  import Chips from './Chips.svelte';
  import Mark from './Mark.svelte';
  import Picture from './Picture.svelte';

  const { updates, managers } = app;
  const of = (u: Update) => managerOf(u.id) ?? 'winget';
  const all = $derived([...updates.known, ...updates.shared, ...updates.unknown]);
  const sources = $derived([...Map.groupBy(all, of)].map(([key, some]) => ({ key, name: nameOf(key), count: some.length })));
  /** Several, or one that is not winget: then every line says which. */
  const mixed = $derived(sources.some((s) => s.key !== 'winget'));
  let wanted = $state('all');
  /** Its last update may be gone in the meantime. */
  const source = $derived(sources.length > 1 && sources.some((s) => s.key === wanted) ? wanted : 'all');
  const seen = (some: Update[]) => some.filter((u) => source === 'all' || of(u) === source);
  const known = $derived(seen(updates.known));
  const shared = $derived(seen(updates.shared));
  const unknown = $derived(seen(updates.unknown));
  const list = $derived([...known, ...shared, ...unknown]);
  const checking = $derived(updates.checking || managers.checking);
  /** Those that gave no answer. */
  const silent = $derived([...(updates.failed ? ['winget'] : []), ...Object.keys(managers.troubles)].map(nameOf));
  let chips = $state(36);
  /** All of them, also those the page does not show right now. */
  const chosen = $derived(all.filter((u) => app.wantsUpdate(u) && !app.taken.has(u.id)));
  /** Those the left column counts. What needs a second thought is a choice of its own. */
  const main = $derived([known, shared, unknown].find((some) => some.length) ?? []);
  const byId = (id: string) => all.find((u) => u.id === id);

  const picker = new Picker();
  function pick(update: Update) {
    const reached = picker.reach(list.map((u) => u.id), update.id);
    app.setUpdates(list.filter((u) => reached.includes(u.id)), !app.wantsUpdate(update));
  }

  function items(id: string): MenuItem[] {
    const update = byId(id);
    if (!update) return [];
    const reason = app.taken.has(id) ? t('taken') : undefined;
    const wanted = app.wantsUpdate(update);
    const program = app.programs.find((p) => p.id === update.program && p.removal !== 'driveMissing');
    return [
      ...(wanted && chosen.length > 1 ? [{ label: t('updateSome', { n: chosen.length }), reason, run: () => void app.update(chosen.map((u) => u.id)) }] : []),
      { label: t('updateTo', { y: update.to }), reason, run: () => void app.update([id]) },
      ...(program ? [{ label: t('remove'), reason, run: () => ((app.wanted = program.id), app.selection.clear(), app.previewRemove(program.id)) }] : []),
      ...(reason ? [] : [{ label: t(wanted ? 'deselectIt' : 'select'), run: () => app.setUpdates([update], !wanted) }]),
    ];
  }
  const menu = rowMenu({
    items,
    label: (id) => t('menuOf', { x: byId(id)?.name ?? '' }),
    toggle: (id) => app.taken.has(id) || app.setUpdates([byId(id)!], !app.wantsUpdate(byId(id)!)),
  });
</script>

{#snippet row(update: Update)}
  {const locked = $derived(app.taken.has(update.id))}
  {const selected = $derived(app.wantsUpdate(update))}
  <label class={['line', { selected, locked }]} data-id={update.id}>
    <span class="who">
      <input
        type="checkbox"
        checked={selected}
        aria-disabled={locked || undefined}
        data-tip={locked ? t('taken') : undefined}
        onclick={(e) => (locked ? e.preventDefault() : pick(update))}
      />
      {#if managerOf(update.id)}<Mark id={update.id} name={update.name} size={22} />{:else}<Picture program={{ id: update.program ?? '', name: update.name }} />{/if}
      <b class="clip" data-tip={update.name} data-tip-cut>{update.name}</b>
      {#if update.running.length}<span class="ram small">{t('openNow')}</span>{/if}
    </span>
    {#if mixed}<span class="clip small">{nameOf(of(update))}</span>{/if}
    <span class="clip num small" data-tip={t('fromTo', { x: update.from, y: update.to })} data-tip-cut>
      {update.unknownVersion ? t('toVersion', { y: update.to }) : t('fromTo', { x: update.from, y: update.to })}
    </span>
  </label>
{/snippet}

{#snippet part(some: Update[], title: Key, hint: Key)}
  {#if some.length}
    {const every = $derived(some.every((u) => app.wantsUpdate(u)))}
    <div class="part">
      <div class="over">
        <h2>{t(title)}</h2>
        {#if some !== main && some.length > 1}
          <button class="link" onclick={() => app.setUpdates(some, !every)}>{t(every ? 'deselectAll' : 'selectAll')}</button>
        {/if}
      </div>
      <p class="small">{t(hint)}</p>
    </div>
    {#each some as update (update.id)}{@render row(update)}{/each}
  {/if}
{/snippet}

<svelte:window onpointerdowncapture={picker.keys} onkeydowncapture={picker.keys} />

<div class={['table page', { chips: sources.length > 1 }]} style:--chips="{chips}px" style:--columns={mixed ? 'minmax(0, 11fr) minmax(0, 4fr) minmax(0, 7fr)' : 'minmax(0, 11fr) minmax(0, 9fr)'}>
  <div class="head">
    <div class="bar">
      <h1>{t('updates')}</h1>
      <p class="small clip" aria-live="polite">
        {#if checking || (!updates.list && !updates.failed)}{t('updatesLoading')}
        {:else if updates.failed && updates.list && silent.length === 1 && !mixed}{t('updatesFailed')}
        {:else if silent.length && list.length}{t('withoutAnswer', { L: join(silent) })}
        {:else if updates.checkedAt !== null}{t('checkedAt', { t: time(updates.checkedAt) })}{/if}
      </p>
      {#if list.length}
        {#if !main.every((u) => app.wantsUpdate(u))}<button class="button" onclick={() => app.setUpdates(main, true)}>{t('selectAll')}</button>{/if}
        {#if chosen.some((u) => list.includes(u))}<button class="button" onclick={() => app.setUpdates(list, false)}>{t('deselectAll')}</button>{/if}
      {/if}
      {#if updates.list || updates.checking}
        <button class="button" aria-disabled={checking || undefined} onclick={() => checking || app.lookAround()}>{t('checkAgain')}</button>
      {/if}
    </div>
    {#if sources.length > 1}
      <div bind:offsetHeight={chips}><Chips label={t('source')} options={[{ key: 'all', name: t('allApps'), count: all.length }, ...sources]} value={source} pick={(key) => (wanted = key)} /></div>
    {/if}
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" {...menu} tabindex="-1">
    {#if updates.list?.length}
      {#each known as update (update.id)}{@render row(update)}{/each}
      {@render part(shared, 'sharedUpdates', 'sharedUpdatesHint')}
      {@render part(unknown, 'unknownVersions', 'unknownVersionsHint')}
    {:else if updates.list}
      <!-- As long as one is still thinking, nobody knows. -->
      {#if managers.checking}<p class="empty"></p>
      {:else if silent.length && !updates.failed}<p class="empty">{t('withoutAnswer', { L: join(silent) })} {t('restCurrent')}</p>
      {:else}<p class="empty">{t(updates.failed ? 'updatesFailed' : 'updatesNone')}</p>{/if}
    {:else if updates.failed && !updates.checking}
      <div class="empty">
        <p>{t('updatesFailed')}</p>
        <div class="buttons"><button class="button" onclick={() => app.lookAround()}>{t('tryAgain')}</button></div>
      </div>
    {/if}
  </div>
</div>
