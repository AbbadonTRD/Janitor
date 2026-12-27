<script lang="ts">
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { bridge } from '../bridge/index.ts';
  import type { Run } from '../bridge/types.ts';
  import { join } from '../lib/format.ts';
  import { again, isGone, isOver, itemState, note, saysItAll, screen, showable, withoutFile, type Action } from '../lib/removal.ts';
  import { app, type Queued } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Back from './Back.svelte';
  import Helper from './Helper.svelte';
  import ItemMark from './ItemMark.svelte';
  import Leftovers from './Leftovers.svelte';
  import LeftoversDo from './LeftoversDo.svelte';
  import ReportThis from './ReportThis.svelte';
  import RunLine from './RunLine.svelte';
  import Track from './Track.svelte';

  let { run }: { run: Run } = $props();

  const now = $derived(screen(run, join, app.yes, app.outside));
  const over = $derived(isOver(run));
  const name = $derived(run.items[run.current ?? 0]?.name ?? '');
  const failed = $derived(again(run));
  const next = $derived(over && (app.queue.length > 0 || failed.length > 0 || app.renewable.length > 0));
  /** With nothing else to go on with, this is the main button. Otherwise it stands with the app it is about. */
  const onlyRenews = $derived(over && !app.queue.length && !failed.length && app.renewable.length > 0);
  /** What only has to be closed is asked that first. */
  const shows = $derived(showable(run).filter((id) => !app.closable.includes(id) || app.stubborn.includes(id)));
  /** Another try alone would end the same way. */
  const onlyOpen = $derived(failed.length > 0 && failed.every((id) => app.closable.includes(id)));
  const busy = $derived(app.starting || app.shutting);

  /** Of those whose file is gone, the ones whose maker has a page. */
  const paged = new SvelteSet<string>();
  $effect(() => {
    for (const id of withoutFile(run)) bridge.about(id).then((about) => about?.homepage && paged.add(id), console.error);
  });

  /** What the programs left behind comes last, once nothing else has to go on. */
  const looksBack = $derived(over && !next && run.kind === 'remove' && run.backup !== null && run.items.some(isGone));
  $effect(() => {
    const { backup } = run;
    if (looksBack && backup !== null) untrack(() => app.left.show(backup));
  });

  /** Cancelling now could leave something half done. */
  let sure = $state(false);
  $effect(() => {
    // Another program, another question.
    void run.current;
    void over;
    sure = false;
  });
  function click({ answer, sure: asks }: Action) {
    if (asks) sure = true;
    else void app.answer(answer);
  }
  function cancel() {
    sure = false;
    void app.answer('cancel');
  }

  const LATER = { remove: 'queueRemove', update: 'queueUpdate', install: 'queueInstall', uninstall: 'queueUninstall' } as const satisfies Record<Queued['kind'], string>;

  let list = $state<HTMLElement>();
  // A long list follows the program that has its turn.
  $effect(() => {
    if (run.current !== null) list?.children[run.current]?.scrollIntoView({ block: 'nearest' });
  });
</script>

<div class="about" aria-live="polite">
  {#if app.closing}
    <h2 tabindex="-1">{t('closeTitle')}</h2>
    <p>{t('closeText', { x: name })}</p>
  {:else}
    <h2 tabindex="-1">{t(...now.title)}</h2>
    {#if now.helper}<Helper />{/if}
    {#each now.texts as text (text[0])}<p>{t(...text)}</p>{/each}
  {/if}
</div>

{#if !over}
  <div class="progress">
    <!-- While the person has to do something, nothing moves by itself. -->
    {#if !now.yours}
      <Track {run} label={t(...now.title)} />
      {#if run.items.length > 1 && run.current !== null}<span class="small num count">{t('partOf', { n: run.current + 1, m: run.items.length })}</span>{/if}
      <RunLine {run} />
    {/if}
  </div>
{/if}

<div class="do">
  {#if app.answerFailed}<p class="notice" role="alert">{t(app.answerFailed === 'showQuestion' ? 'questionHidden' : 'answerFailed')}</p>{/if}
  {#if app.closing}
    <div class="buttons">
      <button class="button main" onclick={() => app.stay()}>{t('openWait')}</button>
      <button class="button" onclick={() => app.leave()}>{t('closeYes')}</button>
    </div>
  {:else if sure}
    <p><b>{t('cancelText', { x: name })}</b></p>
    <div class="buttons">
      <button class="button main" onclick={() => (sure = false)}>{t('keepGoing')}</button>
      <button class="button" onclick={cancel}>{t('cancelNow')}</button>
    </div>
  {:else if now.actions.length}
    <div class="buttons">
      {#each now.actions as action (action.answer)}
        <button class={['button', { main: action.main }]} aria-disabled={app.answering || undefined} onclick={() => click(action)}>{t(action.label)}</button>
      {/each}
    </div>
  {:else if next}
    <div class="buttons">
      {#if app.queue.length}<button class="button main" aria-disabled={busy || undefined} onclick={() => busy || app.next()}>{t('goOnNext')}</button>{/if}
      {#if onlyOpen}
        <button class={['button', { main: !app.queue.length }]} aria-disabled={busy || undefined} onclick={() => busy || app.closeAndRetry(failed)}>{t('closeAgain')}</button>
      {:else if failed.length}
        <button class={['button', { main: !app.queue.length }]} aria-disabled={busy || undefined} onclick={() => busy || app.retry()}>{t('tryAgain')}</button>
      {/if}
      {#if onlyRenews}<button class="button main" aria-disabled={busy || undefined} onclick={() => busy || app.renew(app.renewable)}>{t('renew')}</button>{/if}
    </div>
    {#if busy}<p class="small">{t(app.shutting ? 'shutting' : 'liveStart')}</p>{:else}<Back />{/if}
    <ReportThis {run} />
  {/if}
</div>

{#snippet rows()}
  {#each run.items as item, i (item.id)}
    <li class={{ current: i === run.current }} aria-current={i === run.current ? 'step' : undefined}>
      <b>{item.name}</b>
      <ItemMark state={item.state} />
      <span>{t(itemState(item, run))}{#if app.stubborn.includes(item.id) && app.closable.includes(item.id)}. {t('cannotClose', { x: item.name })}{:else if over && app.shut.includes(item.id) && item.note?.startsWith('open')}. {t('noteReopened')}{:else if item.note && i !== run.current}. {t(...note(item.note, run.kind))}{/if}{#if app.renewable.includes(item.id)}{' '}{t('renewText')}{/if}</span>
      {#if shows.includes(item.id)}
        <button class="link" aria-disabled={busy || undefined} onclick={() => busy || app.showInstaller(item.id)}>{t('showInstaller')}</button>
      {:else if !onlyOpen && app.closable.includes(item.id)}
        <button class="link" aria-disabled={busy || undefined} onclick={() => busy || app.closeAndRetry([item.id])}>{t('closeAgain')}</button>
      {:else if !onlyRenews && app.renewable.includes(item.id)}
        <button class="link" aria-disabled={busy || undefined} onclick={() => busy || app.renew([item.id])}>{t('renew')}</button>
      {:else if paged.has(item.id)}
        <button class="link" onclick={() => bridge.openHomepage(item.id).catch(console.error)}>{t('makerPage')}</button>
      {/if}
    </li>
  {/each}
{/snippet}

<!-- The title names a single one already. -->
{#if looksBack}
  <div class="body result">
    {#if !saysItAll(run)}<ul class="run">{@render rows()}</ul>{/if}
    <Leftovers />
  </div>
{:else if app.queue.length || (over ? !saysItAll(run) : run.items.length > 1)}
  <ul class="body run" bind:this={list}>
    {#if over ? !saysItAll(run) : run.items.length > 1}{@render rows()}{/if}
    {#each app.queue as waiting (waiting)}
      <li>
        <b>{t(LATER[waiting.kind], { n: waiting.ids.length })}</b>
        <button class="link" onclick={() => app.drop(waiting)}>{t('queueDrop')}</button>
      </li>
    {/each}
  </ul>
{/if}
<!-- With something to go on with, all of this stands above the list. -->
{#if over && !next}
  <div class="do">
    {#if looksBack}<LeftoversDo />{/if}
    {#if !app.left.clearing}<Back />{/if}
    <ReportThis {run} />
  </div>
{/if}
