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
  let closing = $state<string | null>(null);
  /** Programs that did not close. */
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
  const open = $derived(go.filter((i) => i.running.length));
  /** Programs that others need. */
  const needed = $derived(go.filter((i) => i.others.length));
  const runtimes = $derived(picked.filter((p) => p.group === 'runtimes').map((p) => p.id));
  const tight = $derived(preview !== null && go.length > 0 && preview.neededKb > preview.freeKb);
  /** What to think about before anything else, all in one place. What is known already does not wait for the preview. */
  const heed = $derived(stay.length + open.length + needed.length + runtimes.length > 0 || tight);
  const ready = $derived(stage === 'ready' && go.length > 0 && !app.starting);
  const count = $derived(stage === 'ready' && go.length ? go.length : picked.length);

  async function remove() {
    if (!ready || !preview) return;
    if (preview.asksWindows) return void app.remove(go.map((i) => i.id));
    asking = true;
    await tick();
    no?.focus();
  }
  function yes(e: MouseEvent) {
    // The second half of a double click is no answer to a question that just came up.
    if (e.detail > 1 || !ready) return;
    asking = false;
    void app.remove(go.map((i) => i.id));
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

  async function close(id: string) {
    if (closing !== null) return;
    closing = id;
    const before = key;
    const closed = await bridge.closeProgram(id).catch((e) => (console.error(e), false));
    closing = null;
    if (before !== key) return;
    stubborn = closed ? stubborn.filter((x) => x !== id) : [...stubborn.filter((x) => x !== id), id];
    if (!closed) return;
    // Its button is about to go.
    main?.focus();
    ask(0);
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
      {#each open as item (item.id)}
        <li>
          <p>{t(stubborn.includes(item.id) ? 'cannotClose' : 'isOpen', { x: name(item.id) })}{#if item.settingsKb !== null && !stubborn.includes(item.id)}{' '}{t('closeFirst')}{/if}</p>
          <button class="button" aria-label={t('closeIt', { x: name(item.id) })} aria-disabled={closing !== null || undefined} onclick={() => close(item.id)}>{t('close')}</button>
        </li>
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
      <button class="button main" bind:this={main} aria-disabled={!ready || undefined} onclick={remove}>{t('removeSome', { n: count })}</button>
      <button class="button" aria-disabled={app.starting || undefined} onclick={() => app.selection.clear()}>{t('clearSelection')}</button>
    </div>
  {/if}
</div>
