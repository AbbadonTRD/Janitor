<script lang="ts">
  import { tick } from 'svelte';
  import type { MenuItem } from '../lib/menu.ts';

  interface Props {
    label: string;
    items: MenuItem[];
    x: number;
    y: number;
    /** `x` is where it ends and not where it begins. */
    ends?: boolean;
    /** Opened with the keyboard, so the first entry is marked. */
    keys: boolean;
    /** `back`: the focus should go back to where it came from. */
    close(back: boolean): void;
  }
  let { label, items, x, y, ends = false, keys, close }: Props = $props();

  const EDGE = 8;
  // The mark is the focus. Pointer and arrow keys move the same one, so there are never two.
  const mark = (e: PointerEvent & { currentTarget: HTMLElement }) => e.currentTarget !== document.activeElement && e.currentTarget.focus({ preventScroll: true });
  const unmark = () => box.focus({ preventScroll: true });

  let box: HTMLElement;
  let place = $state.raw<{ x: number; y: number } | null>(null);

  $effect(() => {
    const { offsetWidth: width, offsetHeight: height } = box;
    place = { x: Math.max(EDGE, Math.min(ends ? x - width : x, innerWidth - width - EDGE)), y: Math.max(EDGE, Math.min(y, innerHeight - height - EDGE)) };
    void tick().then(() => (keys ? entries()[0] : box)?.focus({ preventScroll: true }));
  });

  // The end of an older scroll must not close it right away.
  let settled = false;
  $effect(() => {
    const timer = setTimeout(() => (settled = true), 60);
    return () => clearTimeout(timer);
  });

  const entries = () => [...box.querySelectorAll<HTMLElement>('[role="menuitem"]')];

  function choose(item: MenuItem) {
    if (item.reason !== undefined) return;
    close(true);
    item.run();
  }

  function key(e: KeyboardEvent) {
    const all = entries();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next = { ArrowDown: (at + 1) % all.length, ArrowUp: (at < 1 ? all.length : at) - 1, Home: 0, End: all.length - 1 }[e.key];
    if (next !== undefined) all[next]!.focus();
    else if (e.key === 'Escape' || e.key === 'Tab') close(true);
    else return;
    e.preventDefault();
  }
  const outside = (e: Event) => box.contains(e.target as Node) || close(true);
</script>

<svelte:window
  onpointerdowncapture={outside}
  onwheelcapture={outside}
  onscrollcapture={(e) => settled && outside(e)}
  onresize={() => close(true)}
  onblur={(e) => e.target === window && close(true)}
/>

<div
  class="menu"
  role="menu"
  tabindex="-1"
  aria-label={label}
  bind:this={box}
  style:left="{place?.x ?? 0}px"
  style:top="{place?.y ?? 0}px"
  style:visibility={place ? undefined : 'hidden'}
  onkeydown={key}
  onpointerleave={unmark}
>
  {#each items as item (item.label)}
    <button role="menuitem" tabindex="-1" aria-disabled={item.reason !== undefined || undefined} onpointermove={mark} onclick={() => choose(item)}>
      {item.label}
      {#if item.reason}<small>{item.reason}</small>{/if}
    </button>
  {/each}
</div>
