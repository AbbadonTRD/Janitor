<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import { bundle } from '../lib/bundle.svelte.ts';
  import type { CatalogApp } from '../bridge/types.ts';
  import type { Entry } from '../lib/bundle.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import { onGithub } from '../lib/market.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Mark from './Mark.svelte';

  const { entries } = $derived(bundle.plan);
  const from = ({ id, extra }: CatalogApp) => {
    const key = managerOf(id);
    return key ? nameOf(key) : !extra ? 'winget' : onGithub({ extra }) ? 'GitHub' : new URL(extra.page).host;
  };
  const said = ({ app: a, state, needs }: Entry) =>
    state === 'taken' || app.taken.has(a.id) ? t('taken') : state === 'here' ? t('isHere') : state === 'out' ? t('leftOut') : state === 'needs' ? t('needsIt', { x: needs! }) : t('willCome');

  let title: HTMLElement;
  // The button that opened it is gone.
  onMount(() => {
    if (bundle.moved) title.focus({ preventScroll: true });
    bundle.moved = false;
  });

  // What is there by now shows after a run and when the page opens again.
  $effect(() => {
    if (bundle.stale) untrack(() => void bundle.refresh());
  });
</script>

<div class="table page" style:--columns="minmax(0, 10fr) minmax(0, 4fr) minmax(0, 3fr) minmax(0, 5fr)">
  <div class="head">
    <div class="bar">
      <h1 tabindex="-1" bind:this={title}>{t('appList')}</h1>
      <p class="small clip" data-tip={bundle.opened?.file} data-tip-cut>{t('listFile', { x: bundle.opened?.file ?? '', n: entries.length })}</p>
      <button class="button" onclick={() => bundle.choose()}>{t('otherFile')}</button>
    </div>
  </div>
  <div class="rows">
    {#each entries as entry (entry.app.id)}
      {const { app: a, state } = $derived(entry)}
      {const can = $derived((state === 'comes' || state === 'out') && !app.taken.has(a.id))}
      <svelte:element this={can ? 'label' : 'div'} class={['line', { selected: can && state === 'comes', locked: !can }]} data-id={a.id}>
        <span class="who">
          {#if can}<input type="checkbox" checked={state === 'comes'} onclick={() => bundle.leave(a.id, state === 'comes')} />{:else}<span class="box"></span>{/if}
          <Mark id={a.id} name={a.name} program={a.program} size={22} />
          <b class="clip" data-tip={a.name} data-tip-cut>{a.name}</b>
        </span>
        <span class="clip small">{from(a)}</span>
        <span class="clip num small" data-tip={a.installed || a.version} data-tip-cut>{a.installed || a.version}</span>
        {#if state === 'page'}
          <span><button class="link" onclick={() => bridge.openHomepage(a.id).catch(console.error)}>{t(onGithub(a) ? 'onGithub' : 'homepage')}</button></span>
        {:else}
          <span class="clip small" data-tip={said(entry)} data-tip-cut>{said(entry)}</span>
        {/if}
      </svelte:element>
    {:else}
      <p class="empty">{t('listEmpty')}</p>
    {/each}
  </div>
</div>
