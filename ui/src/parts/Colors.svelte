<script lang="ts">
  import { COLORS, type ColorName } from '../bridge/types.ts';
  import { fromHex, fromHsv, toHex, toHsv, tones, type Hsv } from '../lib/color.ts';
  import { chooseByArrow } from '../lib/radio.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const SLIDERS = [
    ['hue', 360],
    ['saturation', 100],
    ['lightness', 100],
  ] as const;

  const { color, customColor } = $derived(app.settings);
  /** What the sliders show while they move. */
  let moving = $state.raw<Hsv | null>(null);
  // Grey has no hue: the sliders keep the last one as long as the color is still the same.
  let kept = $state.raw<Hsv | null>(null);
  const saved = $derived(kept && toHex(fromHsv(kept)) === customColor ? kept : toHsv(fromHex(customColor) ?? [0, 0, 0]));
  const hsv = $derived(moving ?? saved);
  const shown = $derived(toHex(fromHsv(hsv)));

  const css = (hsv: Hsv) => toHex(fromHsv(hsv));
  const tracks = $derived.by(() => {
    const [h, s, v] = hsv;
    const line = (colors: string[]) => `linear-gradient(90deg, ${colors.join(', ')})`;
    return [
      line([0, 60, 120, 180, 240, 300, 359.9].map((x) => css([x, 100, 100]))),
      line([css([h, 0, v]), css([h, 100, v])]),
      line(['#000', css([h, s, 100])]),
    ];
  });

  function slide(i: number, value: number) {
    moving = hsv.map((old, j) => (i === j ? value : old)) as Hsv;
    app.preview = { color: 'custom', customColor: css(moving) };
  }
  function release() {
    if (!moving) return;
    kept = moving;
    app.set('customColor', css(moving));
    moving = null;
    app.preview = null;
  }
  function type(e: Event & { currentTarget: HTMLInputElement }) {
    const rgb = fromHex(e.currentTarget.value);
    if (rgb && toHex(rgb) !== customColor) app.set('customColor', toHex(rgb));
  }
  const point = (name: ColorName | null) => (app.preview = name && { color: name });
</script>

<p><span class="strong">{t(app.preview?.color ?? color)}</span>. {t('highlightHint')}</p>
<div class="colors" role="radiogroup" tabindex="-1" aria-label={t('highlight')} onkeydown={chooseByArrow}>
  {#each COLORS as name (name)}
    {const tone = $derived(tones(name, shown, app.dark))}
    <button
      class="color"
      role="radio"
      aria-checked={color === name}
      tabindex={color === name ? 0 : -1}
      aria-label={t(name)}
      data-tip={t(name)}
      style:--fill={tone.dot}
      style:--on-fill={tone.onDot}
      onclick={() => app.set('color', name)}
      onpointerenter={() => point(name)}
      onpointerleave={() => point(null)}
    >
      {#if color === name}<Glyph name="check" />{:else if name === 'custom'}<Glyph name="plus" />{/if}
    </button>
  {/each}
</div>
{#if color === 'custom'}
  <div class="sliders">
    {#each SLIDERS as [name, max], i (name)}
      <label for="color-{name}">{t(name)}</label>
      <input
        id="color-{name}"
        type="range"
        min="0"
        {max}
        value={Math.round(hsv[i]!)}
        style:--track={tracks[i]}
        oninput={(e) => slide(i, e.currentTarget.valueAsNumber)}
        onchange={release}
      />
    {/each}
    <label for="color-code">{t('colorCode')}</label>
    <input
      id="color-code"
      type="text"
      maxlength="7"
      autocomplete="off"
      spellcheck="false"
      value={shown}
      oninput={type}
      onblur={(e) => (e.currentTarget.value = shown)}
    />
  </div>
{/if}
