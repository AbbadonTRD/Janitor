import type { ColorName } from '../bridge/types.ts';

export type Rgb = [number, number, number];
export type Hsv = [hue: number, saturation: number, value: number];
export type Theme = 'dark' | 'light';

/** CSS colors that come from one highlight color. */
export interface Tones {
  accent: string;
  accentHover: string;
  onAccent: string;
  accentText: string;
  /** Selected row. */
  row: string;
  /** Chosen section or option. */
  choice: string;
  /** Below the pointer. */
  hover: string;
  /** Dot in the settings, also the bar while something runs. */
  dot: string;
  onDot: string;
}

// The same values as in styles/base.css. On light it is the darkest band in the metal, see styles/metal.css.
export const BASE: Record<Theme, Rgb> = { dark: [34, 36, 38], light: [178, 186, 192] };
export const TEXT: Record<Theme, Rgb> = { dark: [240, 241, 242], light: [20, 24, 27] };
export const MUTED: Record<Theme, Rgb> = { dark: [189, 192, 195], light: [50, 56, 61] };

/** OKLCH: hue, chroma, lightness on dark and on light. */
export const ACCENTS: Record<Exclude<ColorName, 'custom'>, [hue: number, chroma: number, dark: number, light: number]> = {
  night: [262, 0.15, 0.43, 0.37],
  green: [160, 0.1, 0.522, 0.475],
  indigo: [282, 0.17, 0.54, 0.5],
  blue: [257, 0.15, 0.54, 0.5],
  teal: [205, 0.09, 0.52, 0.47],
  amber: [80, 0.14, 0.8, 0.78],
  coral: [30, 0.16, 0.56, 0.53],
  magenta: [345, 0.17, 0.55, 0.5],
  graphite: [250, 0.006, 0.86, 0.34],
};

/** Where the light meets the metal, together with the calm surface of the middle. */
export const SHINE: Record<Theme, Rgb> = { dark: [66, 68, 71], light: [255, 255, 255] };

const WHITE: Rgb = [255, 255, 255];
const INK: Rgb = [20, 23, 26];

const toLinear = (v: number) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4);
const fromLinear = (v: number) => 255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
const clamp = (v: number, low: number, high: number) => Math.min(high, Math.max(low, v));

/** A color the screen cannot show loses chroma until it can. */
function fromOklch(l: number, c: number, h: number): Rgb {
  for (let chroma = Math.max(c, 0); ; chroma = Math.max(chroma - 0.003, 0)) {
    const a = chroma * Math.cos((h * Math.PI) / 180);
    const b = chroma * Math.sin((h * Math.PI) / 180);
    const L = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
    const M = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
    const S = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
    const linear = [
      4.0767416621 * L - 3.3077115913 * M + 0.2309699292 * S,
      -1.2684380046 * L + 2.6097574011 * M - 0.3413193965 * S,
      -0.0041960863 * L - 0.7034186147 * M + 1.707614701 * S,
    ];
    if (chroma === 0 || linear.every((v) => v > -0.0005 && v < 1.0005)) return linear.map((v) => Math.round(fromLinear(clamp(v, 0, 1)))) as Rgb;
  }
}

function toOklch(color: Rgb): [l: number, c: number, h: number] {
  const [r, g, b] = color.map(toLinear) as Rgb;
  const L = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const M = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const S = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const x = 1.9779984951 * L - 2.428592205 * M + 0.4505937099 * S;
  const y = 0.0259040371 * L + 0.7827717662 * M - 0.808675766 * S;
  return [0.2104542553 * L + 0.793617785 * M - 0.0040720468 * S, Math.hypot(x, y), ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360];
}

const luminance = (color: Rgb) => 0.2126 * toLinear(color[0]) + 0.7152 * toLinear(color[1]) + 0.0722 * toLinear(color[2]);

/** WCAG contrast, 1 to 21. */
export function contrast(a: Rgb, b: Rgb): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const css = (color: Rgb, alpha?: number) => `rgb(${color.join(' ')}${alpha === undefined ? '' : ` / ${alpha}`})`;

export const toHex = (color: Rgb): string => `#${color.map((v) => v.toString(16).padStart(2, '0')).join('')}`;

export function fromHex(text: string): Rgb | null {
  const match = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(text.trim());
  return match ? (match.slice(1).map((v) => parseInt(v, 16)) as Rgb) : null;
}

export function toHsv([r, g, b]: Rgb): Hsv {
  const max = Math.max(r, g, b);
  const range = max - Math.min(r, g, b);
  const sixth = range === 0 ? 0 : max === r ? (g - b) / range : max === g ? 2 + (b - r) / range : 4 + (r - g) / range;
  return [(60 * sixth + 360) % 360, max === 0 ? 0 : (range / max) * 100, (max / 255) * 100];
}

export function fromHsv([h, s, v]: Hsv): Rgb {
  return [5, 3, 1].map((n) => {
    const k = (n + h / 60) % 6;
    return Math.round(((255 * v) / 100) * (1 - (s / 100) * clamp(Math.min(k, 4 - k), 0, 1)));
  }) as Rgb;
}

/** All tones of a highlight color. Text on it is always readable. */
export function tones(name: ColorName, custom: string, dark: boolean): Tones {
  const own = name === 'custom' ? (fromHex(custom) ?? INK) : null;
  const [hue, chroma, onDark, onLight] = own ? ownAccent(own) : ACCENTS[name as keyof typeof ACCENTS];
  const wanted = dark ? onDark : onLight;
  const lightness = own ? clamp(wanted, dark ? 0.42 : 0, dark ? 1 : 0.86) : wanted;

  let fill = own && lightness === wanted ? own : fromOklch(lightness, chroma, hue);
  // Almost enough for white text: a barely visible step darker instead of dark text.
  const close = contrast(fill, WHITE);
  if (close >= 3.8 && close < 4.5) for (let l = lightness; contrast(fill, WHITE) < 4.5; l -= 0.003) fill = fromOklch(l, chroma, hue);
  const white = contrast(fill, WHITE) >= 4.5 || contrast(fill, WHITE) > contrast(fill, INK);
  const hover = white ? lightness - 0.045 : lightness + (lightness > 0.92 ? -0.05 : 0.04);

  // The rows carry the color itself, not a grey with a hint of it.
  const tint = fromOklch(clamp(lightness, dark ? 0.42 : 0.56, dark ? 0.47 : 0.8), chroma, hue);
  const dot = own ? fill : fromOklch(dotLightness(name, dark), chroma, hue);
  return {
    accent: css(fill),
    accentHover: css(fromOklch(hover, chroma, hue)),
    onAccent: css(white ? WHITE : INK),
    accentText: css(fromOklch(dark ? 0.81 : 0.35, Math.min(chroma, 0.13), hue)),
    row: css(tint, readable(tint, dark, dark ? 0.5 : 0.42)),
    choice: css(tint, readable(tint, dark, dark ? 0.7 : 0.56)),
    hover: css(tint, readable(tint, dark, dark ? 0.24 : 0.2)),
    dot: css(dot),
    onDot: css(contrast(dot, WHITE) > 4 ? WHITE : INK),
  };
}

/** As much of the color as wanted, or as much as the text on it can take. */
function readable(tint: Rgb, dark: boolean, wanted: number): number {
  const theme = dark ? 'dark' : 'light';
  const fits = (alpha: number) =>
    [BASE[theme], SHINE[theme]].every((under) => {
      const mixed = tint.map((v, i) => Math.round(v * alpha + under[i]! * (1 - alpha))) as Rgb;
      return contrast(TEXT[theme], mixed) >= 4.6 && contrast(MUTED[theme], mixed) >= 4.6;
    });
  let alpha = wanted;
  while (alpha > 0.06 && !fits(alpha)) alpha -= 0.02;
  return Number(alpha.toFixed(2));
}

function ownAccent(color: Rgb): [number, number, number, number] {
  const [l, c, h] = toOklch(color);
  return [h, c, l, l];
}

function dotLightness(name: ColorName, dark: boolean): number {
  if (name === 'night') return dark ? 0.5 : 0.4;
  if (name === 'graphite') return dark ? 0.86 : 0.34;
  if (dark) return 0.76;
  return name === 'amber' ? 0.78 : 0.58;
}

/** Sets theme and highlight color for the whole page. */
export function paint(dark: boolean, color: ColorName, custom: string): void {
  const { style, dataset } = document.documentElement;
  dataset.theme = dark ? 'dark' : 'light';
  const x = tones(color, custom, dark);
  for (const [variable, value] of [
    ['--accent', x.accent],
    ['--accent-hover', x.accentHover],
    ['--on-accent', x.onAccent],
    ['--accent-text', x.accentText],
    ['--row', x.row],
    ['--choice', x.choice],
    ['--hover', x.hover],
    ['--bar', x.dot],
  ] as const) style.setProperty(variable, value);
}
