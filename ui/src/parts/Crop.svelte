<script lang="ts">
  import { frame, isFrame, type Area, type Grip } from '../lib/report.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  let { picture }: { picture: { url: string; width: number; height: number } } = $props();

  const { report } = app;
  const GRIPS = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'] as const;
  const { width, height } = $derived(picture);
  const { x, y, w, h } = $derived(report.area);
  const all = $derived(w === width && h === height);
  const part = (v: number, of: number) => `${(v / of) * 100}%`;

  let field = $state<HTMLElement>();
  let held: { grip: Grip; was: Area; from: { x: number; y: number } } | null = null;

  const point = (e: PointerEvent) => {
    const box = field!.getBoundingClientRect();
    return { x: ((e.clientX - box.left) / box.width) * width, y: ((e.clientY - box.top) / box.height) * height };
  };
  function down(e: PointerEvent) {
    if (e.button) return;
    const target = e.target as HTMLElement;
    // Around everything there is nowhere to move it, so a new one begins.
    const grip = (target.dataset.grip as Grip | undefined) ?? (!all && target.matches('.frame') ? 'move' : 'new');
    held = { grip, was: report.area, from: point(e) };
    field!.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (held) report.area = frame(held.grip, held.was, held.from, point(e), width, height);
  }
  function up() {
    if (held && !isFrame(report.area)) report.area = held.was;
    held = null;
  }

  const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter') void report.use(true);
    const way = ARROWS[e.key];
    if (!way) return;
    e.preventDefault();
    const step = Math.round(width / 60);
    report.area = frame(e.shiftKey ? 'se' : 'move', report.area, { x: 0, y: 0 }, { x: way[0] * step, y: way[1] * step }, width, height);
  }
  $effect(() => field?.focus({ preventScroll: true }));
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (report.whole = null)} />

<div class="crop">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="cut" role="application" aria-label={t('cropFrame')} tabindex="0" style:aspect-ratio="{width} / {height}" style:--ratio={width / height} bind:this={field} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onkeydown={key}>
    <img src={picture.url} alt="" draggable="false" />
    <div class={{ frame: true, all }} style:left={part(x, width)} style:top={part(y, height)} style:width={part(w, width)} style:height={part(h, height)}>
      {#each GRIPS as grip (grip)}<i data-grip={grip}></i>{/each}
    </div>
  </div>
</div>
