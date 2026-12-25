<script lang="ts">
  import type { Update } from '../bridge/types.ts';
  import { time } from '../lib/format.ts';
  import type { MenuItem } from '../lib/menu.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Picture from './Picture.svelte';

  const updates = app.updates;
  const list = $derived([...updates.known, ...updates.unknown]);
  const chosen = $derived(list.filter((u) => app.wantsUpdate(u) && !app.taken.has(u.id)));
  /** Those the left column counts. What has no known version is a choice of its own. */
  const main = $derived(updates.known.length ? updates.known : updates.unknown);
  const allUnknown = $derived(updates.unknown.every((u) => app.wantsUpdate(u)));
  const byId = (id: string) => list.find((u) => u.id === id);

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
      <Picture program={{ id: update.program ?? '', name: update.name }} />
      <b class="clip" data-tip={update.name} data-tip-cut>{update.name}</b>
      {#if update.running.length}<span class="ram small">{t('openNow')}</span>{/if}
    </span>
    <span class="clip num small" data-tip={t('fromTo', { x: update.from, y: update.to })} data-tip-cut>
      {update.unknownVersion ? t('toVersion', { y: update.to }) : t('fromTo', { x: update.from, y: update.to })}
    </span>
  </label>
{/snippet}

<svelte:window onpointerdowncapture={picker.keys} onkeydowncapture={picker.keys} />

<div class="table page" style:--columns="minmax(0, 11fr) minmax(0, 9fr)">
  <div class="head">
    <div class="bar">
      <h1>{t('updates')}</h1>
      <p class="small clip" aria-live="polite">
        {#if updates.checking || (!updates.list && !updates.failed)}{t('updatesLoading')}
        {:else if updates.failed && updates.list}{t('updatesFailed')}
        {:else if updates.checkedAt !== null}{t('checkedAt', { t: time(updates.checkedAt) })}{/if}
      </p>
      {#if list.length}
        {#if !main.every((u) => app.wantsUpdate(u))}<button class="button" onclick={() => app.setUpdates(main, true)}>{t('selectAll')}</button>{/if}
        {#if chosen.length}<button class="button" onclick={() => app.setUpdates(list, false)}>{t('deselectAll')}</button>{/if}
      {/if}
      {#if updates.list || updates.checking}
        <button class="button" aria-disabled={updates.checking || undefined} onclick={() => updates.checking || updates.check()}>{t('checkAgain')}</button>
      {/if}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" {...menu} tabindex="-1">
    {#if updates.list?.length}
      {#each updates.known as update (update.id)}{@render row(update)}{/each}
      {#if updates.unknown.length}
        <div class="part">
          <div class="over">
            <h2>{t('unknownVersions')}</h2>
            {#if updates.known.length && updates.unknown.length > 1}
              <button class="link" onclick={() => app.setUpdates(updates.unknown, !allUnknown)}>{t(allUnknown ? 'deselectAll' : 'selectAll')}</button>
            {/if}
          </div>
          <p class="small">{t('unknownVersionsHint')}</p>
        </div>
        {#each updates.unknown as update (update.id)}{@render row(update)}{/each}
      {/if}
    {:else if updates.list}
      <p class="empty">{t(updates.failed ? 'updatesFailed' : 'updatesNone')}</p>
    {:else if updates.failed && !updates.checking}
      <div class="empty">
        <p>{t('updatesFailed')}</p>
        <div class="buttons"><button class="button" onclick={() => updates.check()}>{t('tryAgain')}</button></div>
      </div>
    {/if}
  </div>
</div>
