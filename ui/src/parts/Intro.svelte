<script lang="ts">
  import { onMount } from 'svelte';
  import { around, cardAt, HERE, ringAt, STOPS, type Box } from '../lib/intro.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const id = $props.id();
  const from = app.section;
  let at = $state(0);
  let ring = $state.raw<Box | null>(null);
  let spot = $state.raw({ x: 0, y: 0 });
  let card: HTMLElement;
  let next: HTMLElement;

  const stop = $derived(STOPS[at]!);
  const last = $derived(at === STOPS.length - 1);

  function find(): Box | null {
    for (const place of stop.at ?? []) {
      const found = [...document.querySelectorAll(place)].slice(0, stop.rows ?? 1).map((e) => e.getBoundingClientRect());
      if (found.length) return ringAt(around(found), innerWidth, innerHeight);
    }
    return null;
  }

  /** Programs still arrive and the window can change its size, so both follow as long as they are there. */
  onMount(() => {
    let known = '';
    let frame = 0;
    const follow = () => {
      const now = find();
      const place = cardAt(now, { width: card.offsetWidth, height: card.offsetHeight }, innerWidth, innerHeight);
      const key = JSON.stringify([now, place]);
      if (key !== known) {
        known = key;
        ring = now;
        spot = place;
      }
      frame = requestAnimationFrame(follow);
    };
    follow();
    next.focus({ preventScroll: true });
    return () => {
      cancelAnimationFrame(frame);
      // Where it goes on. What had the focus before is often gone with its page.
      requestAnimationFrame(() => document.querySelector<HTMLElement>(HERE)?.focus({ preventScroll: true }));
    };
  });

  // A run needs the person, the introduction can wait. It comes back another time.
  $effect(() => {
    if (app.run) app.intro = false;
  });

  function go(to: number) {
    at = to;
    const { page } = STOPS[to]!;
    if (page) app.open(page);
    next.focus({ preventScroll: true });
  }
  function end() {
    app.open(from);
    app.endIntro();
  }
  /** Nothing behind hears a key. */
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key !== 'Escape') return;
    e.preventDefault();
    end();
  }
</script>

<svelte:window onkeydowncapture={key} />

<div class="intro">
  <div class="ring" style:left="{ring?.left ?? innerWidth / 2}px" style:top="{ring?.top ?? innerHeight / 2}px" style:width="{ring ? ring.right - ring.left : 0}px" style:height="{ring ? ring.bottom - ring.top : 0}px"></div>
  <div class="card" role="dialog" aria-modal="true" aria-labelledby="{id}-title" aria-describedby="{id}-text" bind:this={card} style:translate="{Math.round(spot.x)}px {Math.round(spot.y)}px">
    <div aria-live="polite">
      <h2 id="{id}-title">{t(stop.title)}</h2>
      <div id="{id}-text">
        <p>{t(stop.text)}</p>
        {#if last}<p>{t('introAgain')}</p>{/if}
      </div>
    </div>
    <div class="buttons">
      {#if at}<span class="small">{t('introCount', { a: at, b: STOPS.length - 1 })}</span>{/if}
      {#if at > 1}<button class="button" onclick={() => go(at - 1)}>{t('back')}</button>{/if}
      <button class="button main" bind:this={next} onclick={() => (last ? end() : go(at + 1))}>{t(last ? 'introDone' : at ? 'introNext' : 'introShow')}</button>
      {#if !at}<button class="button" onclick={end}>{t('introSkip')}</button>{/if}
    </div>
    {#if at}<button class="drop" aria-label={t('introEnd')} onclick={end}><Glyph name="clear" /></button>{/if}
  </div>
</div>
