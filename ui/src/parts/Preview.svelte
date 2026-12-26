<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import type { Program, RemovePreview } from '../bridge/types.ts';
  import { join, size } from '../lib/format.ts';
  import { going, note, startNote, staying, steps } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Steps from './Steps.svelte';

  let { picked }: { picked: Program[] } = $props();

  /** The selection often changes several times in a row. */
  const CALM = 200;

  let preview = $state.raw<RemovePreview | null>(null);
  let stage = $state<'loading' | 'ready' | 'failed'>('loading');
  /** Where Windows does not ask, the app does. */
  let asking = $state(false);
  let closing = $state(false);
  /** Programs that did not close. They are not asked again, only the person can do it now. */
  let stubborn = $state.raw<string[]>([]);
  let main = $state<HTMLElement>();
  let no = $state<HTMLElement>();

  const ids = $derived(picked.map((p) => p.id));
  const key = $derived(ids.join('\n'));
  const names = $derived(new Map(picked.map((p) => [p.id, p.name])));
  const name = (id: string) => names.get(id) ?? id;

  // Only the newest question counts, answers to older ones are dropped.
  let newest = 0;
  let timer = 0;
  function ask(wait: number) {
    const mine = ++newest;
    clearTimeout(timer);
    stage = 'loading';
    asking = false;
    timer = window.setTimeout(async () => {
      try {
        const answer = await bridge.previewRemove(ids);
        if (mine !== newest) return;
        preview = answer;
        stage = 'ready';
      } catch (e) {
        if (mine !== newest) return;
        console.error(e);
        preview = null;
        stage = 'failed';
      }
    }, wait);
  }
  $effect(() => {
    void key;
    untrack(() => {
      preview = null;
      stubborn = [];
      app.startError = null;
      ask(CALM);
    });
    return () => {
      newest++;
      clearTimeout(timer);
    };
  });

  const go = $derived(preview ? going(preview) : []);
  const stay = $derived([...Map.groupBy(preview ? staying(preview) : [], (i) => i.blocked!)]);
  const list = $derived(preview ? steps(preview, name, join, app.yes, size) : []);
  const open = $derived(go.filter((i) => i.running.length && !stubborn.includes(i.id)));
  const refused = $derived(go.filter((i) => i.running.length && stubborn.includes(i.id)));
  /** Programs that others need. */
  const needed = $derived(go.filter((i) => i.others.length));
  const runtimes = $derived(picked.filter((p) => p.group === 'runtimes').map((p) => p.id));
  const tight = $derived(preview !== null && go.length > 0 && preview.neededKb > preview.freeKb);
  /** What to think about before anything else, all in one place. What is known already does not wait for the preview. */
  const heed = $derived(stay.length + open.length + refused.length + needed.length + runtimes.length > 0 || tight);
  const ready = $derived(stage === 'ready' && go.length > 0 && !app.starting && !closing);
  const count = $derived(stage === 'ready' && go.length ? go.length : picked.length);

  async function remove() {
    if (!ready || !preview) return;
    if (preview.asksWindows) return void begin();
    asking = true;
    await tick();
    no?.focus();
  }
  function yes(e: MouseEvent) {
    // The second half of a double click is no answer to a question that just came up.
    if (e.detail > 1 || !ready) return;
    asking = false;
    void begin();
    void toMain();
  }
  async function toMain() {
    await tick();
    main?.focus();
  }
  function cancel() {
    asking = false;
    void toMain();
  }
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !asking || e.defaultPrevented) return;
    e.preventDefault();
    cancel();
  }
  /** A key that is held down must not answer the next question as well. */
  const once = (e: KeyboardEvent) => e.repeat && e.key === 'Enter' && e.preventDefault();

  /** What is open is closed first. Some lock their files completely, and nobody could save those. */
  async function begin() {
    const all = go.map((i) => i.id);
    const before = newest;
    const left = await close(open.map((i) => i.id));
    // Another selection, or none any more.
    if (before !== newest) return;
    if (!left.length) return void app.remove(all);
    stubborn = [...stubborn, ...left];
    ask(0);
  }
  /** Returns those that are still open. */
  async function close(ids: string[]): Promise<string[]> {
    if (!ids.length) return [];
    closing = true;
    const closed = await Promise.all(ids.map((id) => bridge.closeProgram(id).catch((e) => (console.error(e), false))));
    closing = false;
    return ids.filter((_, i) => !closed[i]);
  }

  $effect(() => {
    if (!app.toMain || !main) return;
    app.toMain = false;
    main.focus();
  });
</script>

<svelte:window onkeydown={escape} />

<div class="body" aria-busy={stage === 'loading'}>
  {#if stage === 'failed'}
    <div class="notice" role="alert">
      <p>{t('previewFailed')}</p>
      <button class="button" onclick={() => (ask(0), main?.focus())}>{t('tryAgain')}</button>
    </div>
  {/if}
  {#if heed}
    <ul class="notice heed">
      {#if runtimes.length}
        {const all = $derived(runtimes.length === picked.length)}
        <li>
          <p><b>{t(all ? 'runtimesOnly' : 'runtimesSelected', { n: runtimes.length })}</b> {t('runtimesNeeded', { n: runtimes.length })}</p>
          <!-- Without the runtimes nothing would be left, and for that there is a button already. -->
          {#if !all}<button class="button" onclick={() => app.selection.set(runtimes, false)}>{t('keepRuntimes')}</button>{/if}
        </li>
      {/if}
      {#each stay as [code, items] (code)}
        <li>
          <p>
            {#if go.length || stay.length > 1}{t('staying', { n: items.length, L: join(items.map((i) => name(i.id))) })}{/if}
            {t(...note(code))}
          </p>
        </li>
      {/each}
      {#if preview && tight}<li><p>{t('lowSpace', { g: size(preview.neededKb), f: size(preview.freeKb) })}</p></li>{/if}
      {#if open.length}<li><p>{t('closesFirst', { n: open.length, L: join(open.map((i) => name(i.id))) })}</p></li>{/if}
      {#each refused as item (item.id)}
        <li><p>{t('cannotClose', { x: name(item.id) })}</p></li>
      {/each}
      {#each needed as item (item.id)}
        <li><p>{t('othersToo', { n: item.others.length, x: name(item.id), L: join(item.others) })}</p></li>
      {/each}
    </ul>
  {/if}
  {#if list.length}
    <Steps steps={list.map((s) => ({ ...s, title: t(...s.title), text: t(...s.text) }))} />
  {:else if stage === 'loading' && !preview}
    <p class="muted">{t('checking')}</p>
  {/if}
</div>

<div class="do">
  {#if app.startError !== null}
    <p class="notice" role="alert">{t('startFailed')} {t(...startNote(app.startError))}</p>
  {/if}
  {#if asking}
    <div role="group" aria-labelledby="question">
      <p id="question"><b>{t('removeNow', { n: count })}</b></p>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="buttons" onkeydown={once}>
        <button class="button main" onclick={yes}>{t('remove')}</button>
        <button class="button" bind:this={no} onclick={cancel}>{t('cancel')}</button>
      </div>
    </div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="buttons" onkeydown={once}>
      <button class="button main" bind:this={main} aria-disabled={!ready || undefined} onclick={remove}>{closing ? t('shutting') : t('removeSome', { n: count })}</button>
      <button class="button" aria-disabled={app.starting || undefined} onclick={() => app.selection.clear()}>{t('clearSelection')}</button>
    </div>
  {/if}
</div>
