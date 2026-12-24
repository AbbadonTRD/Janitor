import { expect, test } from 'vitest';
import { COLORS, type ColorName } from '../bridge/types.ts';
import { ACCENTS, BASE, contrast, fromHex, fromHsv, MUTED, SHINE, TEXT, toHex, toHsv, tones, type Rgb } from './color.ts';

const rgb = (css: string): Rgb => css.match(/\d+/g)!.slice(0, 3).map(Number) as Rgb;
const mix = (over: string, base: Rgb): Rgb => {
  const alpha = Number(/\/ ([\d.]+)/.exec(over)![1]);
  return rgb(over).map((v, i) => v * alpha + base[i]! * (1 - alpha)) as Rgb;
};
const cases = COLORS.flatMap((color): [ColorName, 'dark' | 'light'][] => [[color, 'dark'], [color, 'light']]);

test.each(cases)('%s on %s is readable', (color, theme) => {
  const x = tones(color, '#d2478f', theme === 'dark');
  expect(contrast(rgb(x.onAccent), rgb(x.accent))).toBeGreaterThanOrEqual(4.5);
  expect(contrast(rgb(x.onAccent), rgb(x.accentHover))).toBeGreaterThanOrEqual(4.5);
  expect(contrast(rgb(x.accentText), BASE[theme])).toBeGreaterThanOrEqual(4.5);
  for (const row of [x.row, x.choice]) for (const text of [TEXT[theme], MUTED[theme]]) expect(contrast(text, mix(row, BASE[theme]))).toBeGreaterThanOrEqual(4.5);
});

test('plain text is readable', () => {
  for (const theme of ['dark', 'light'] as const) for (const color of [TEXT[theme], MUTED[theme]]) expect(contrast(color, BASE[theme])).toBeGreaterThanOrEqual(4.5);
});

test('any own color stays readable', () => {
  for (const hex of ['#000000', '#ffffff', '#ffff00', '#0000ff', '#808080', '#d2478f', '#336699', '#ff0000'])
    for (const dark of [true, false]) {
      const x = tones('custom', hex, dark);
      expect(contrast(rgb(x.onAccent), rgb(x.accent)), hex).toBeGreaterThanOrEqual(4.5);
      const theme = dark ? 'dark' : 'light';
      expect(contrast(rgb(x.accentText), BASE[theme]), hex).toBeGreaterThanOrEqual(4.5);
      // Also where the light meets the metal.
      for (const under of [BASE[theme], SHINE[theme]])
        for (const row of [x.row, x.choice, x.hover]) for (const text of [TEXT[theme], MUTED[theme]]) expect(contrast(text, mix(row, under)), `${hex} ${row}`).toBeGreaterThanOrEqual(4.5);
    }
});

test('every color but the own one has its values', () => {
  expect(Object.keys(ACCENTS)).toEqual(COLORS.filter((color) => color !== 'custom'));
});

test('color code and sliders say the same', () => {
  expect(fromHex('#336699')).toEqual([51, 102, 153]);
  expect(fromHex('336699')).toEqual([51, 102, 153]);
  for (const wrong of ['#33669', 'rebeccapurple', '', '#3366991']) expect(fromHex(wrong)).toBeNull();
  for (const hex of ['#336699', '#000000', '#ffffff', '#d2478f', '#ff0000']) expect(toHex(fromHsv(toHsv(fromHex(hex)!)))).toBe(hex);
});
