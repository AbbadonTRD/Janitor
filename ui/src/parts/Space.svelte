<script lang="ts">
  import type { Junk } from '../bridge/types.ts';
  import { join, size } from '../lib/format.ts';
  import { Picker } from '../lib/picker.ts';
  import { rowMenu } from '../lib/rows.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const { space } = app;
  const TEXT = {
    temp: ['junkTemp', 'junkTempText'],
    browserCaches: ['junkBrowserCaches', 'junkBrowserCachesText'],
    updaters: ['junkUpdaters', 'junkUpdatersText'],
    crashes: ['junkCrashes', 'junkCrashesText'],
    shaders: ['junkShaders', 'junkShadersText'],
    bin: ['junkBin', 'junkBinText'],
  } as const;

  const list = $derived(space.list ?? []);
  const all = $derived(list.every((j) => space.wants(j)));
  const byId = (id: string) => list.find((j) => j.id === id)!;
  const picker = new Picker();
  function pick(junk: Junk) {
    const reached = picker.reach(list.map((j) => j.id), junk.id);
    space.set(list.filter((j) => reached.includes(j.id)), !space.wants(junk));
  }
  const toggle = (id: string) => space.set([byId(id)], !space.wants(byId(id)));
  const menu = rowMenu({
    items: (id) => (byId(id) ? [{ label: t(space.wants(byId(id)) ? 'deselectIt' : 'select'), reason: locked ? t('locked') : undefined, run: () => toggle(id) }] : []),
    label: (id) => t('menuOf', { x: t(TEXT[byId(id).id][0]) }),
    toggle: (id) => locked || toggle(id),
  });

  const locked = $derived(app.running || space.cleaning);
  void space.load();
</script>

<svelte:window onpointerdowncapture={picker.keys} onkeydowncapture={picker.keys} />

<div class="table page">
  <div class="head">
    <div class="bar">
      <h1>{t('space')}</h1>
      <p></p>
      {#if !locked}
        {#if !all}<button class="button" onclick={() => space.set(list, true)}>{t('selectAll')}</button>{/if}
        {#if list.some((j) => space.wants(j))}<button class="button" onclick={() => space.set(list, false)}>{t('deselectAll')}</button>{/if}
      {/if}
    </div>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="rows" {...menu} tabindex="-1">
    {#each list as junk (junk.id)}
      <label class={['entry', { selected: space.wants(junk), locked }]} data-id={junk.id}>
        <input
          type="checkbox"
          checked={space.wants(junk)}
          aria-disabled={locked || undefined}
          data-tip={app.running ? t('locked') : undefined}
          onclick={(e) => (locked ? e.preventDefault() : pick(junk))}
        />
        <span class="words">
          <b>{t(TEXT[junk.id][0])}</b>
          <span class="small">{t(TEXT[junk.id][1])}</span>
          {#if junk.open.length}<span class="small">{t('junkOpen', { L: join(junk.open) })}</span>{/if}
        </span>
        <span class="num">{size(junk.kb)}</span>
      </label>
    {:else}
      <div class="empty">
        <p aria-live="polite">{t(space.failed ? 'junkFailed' : space.list ? 'junkNone' : 'junkLoading')}</p>
        {#if space.failed}<div class="buttons"><button class="button" onclick={() => space.load()}>{t('tryAgain')}</button></div>{/if}
      </div>
    {/each}
  </div>
</div>
