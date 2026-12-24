<script lang="ts">
  import { tick } from 'svelte';

  const GAP = 6;
  const EDGE = 8;

  let tip = $state<{ text: string; x: number; y: number } | null>(null);
  let box = $state<HTMLElement>();
  let target: HTMLElement | null = null;
  let timer = 0;

  function hide() {
    clearTimeout(timer);
    target = null;
    tip = null;
  }

  function plan(next: HTMLElement | null, wait: number) {
    if (next === target) return;
    hide();
    // A name only needs a tip when it is cut off.
    if (!next || ('tipCut' in next.dataset && next.scrollWidth <= next.clientWidth)) return;
    target = next;
    timer = window.setTimeout(() => void show(next), wait);
  }

  async function show(from: HTMLElement) {
    if (!from.isConnected) return hide();
    tip = { text: from.dataset.tip ?? '', x: 0, y: 0 };
    await tick();
    if (!box || !tip) return;
    const around = from.getBoundingClientRect();
    const own = box.getBoundingClientRect();
    const below = around.bottom + GAP + own.height < innerHeight - EDGE;
    tip = {
      ...tip,
      x: Math.max(EDGE, Math.min(around.left, innerWidth - own.width - EDGE)),
      y: below ? around.bottom + GAP : around.top - own.height - GAP,
    };
  }

  const closest = (e: Event) => (e.target instanceof Element ? e.target.closest<HTMLElement>('[data-tip]') : null);
  const focused = (e: Event) => (e.target instanceof HTMLElement && e.target.matches('[data-tip]:focus-visible') ? e.target : null);
</script>

<svelte:window
  onpointerover={(e) => plan(closest(e), 450)}
  onfocusin={(e) => plan(focused(e), 150)}
  onpointerdowncapture={hide}
  onkeydowncapture={hide}
  onwheelcapture={hide}
  onscrollcapture={hide}
  onblur={hide}
/>

{#if tip}
  <div id="tip" role="tooltip" bind:this={box} style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>
{/if}
