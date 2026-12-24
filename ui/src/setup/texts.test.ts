import { expect, test } from 'vitest';
import { choose, say, TEXTS, type Key } from './texts.ts';

const holes = (text: string) => [...text.matchAll(/\{\w\}/g)].map(String).sort();

test('every language says the same things in the same order', () => {
  const keys = Object.keys(TEXTS.de) as Key[];
  for (const [language, texts] of Object.entries(TEXTS)) {
    expect(Object.keys(texts), language).toEqual(keys);
    for (const key of keys) {
      expect(holes(texts[key]), `${language} ${key}`).toEqual(holes(TEXTS.de[key]));
      expect(texts[key], `${language} ${key}`).not.toMatch(/[ß–—]/);
    }
  }
});

test('speaks the language that was chosen, then the one of Windows', () => {
  expect(choose(null, 'de-CH')).toBe('de');
  expect(choose('it', 'de-CH')).toBe('it');
  expect(choose(null, 'pt-BR')).toBe('en');
  expect(say('de')('spaceSay', { x: '20 MB', y: '88 GB' })).toBe('20 MB, frei sind 88 GB');
});
