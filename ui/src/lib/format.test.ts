import { expect, test } from 'vitest';
import { setLanguage } from '../texts/index.svelte.ts';
import { date, setRegion, size } from './format.ts';

const MB = 1024;
const GB = 1024 * MB;

test('region and language are separate', () => {
  setLanguage('de');
  setRegion('en-US');
  expect(date('2026-12-22')).toBe('12/22/2026');
  setRegion('de-CH');
  expect(date('2026-12-22')).toBe('22.12.2026');
  expect(date('2026-03-04')).toBe('04.03.2026');
  setRegion('fr-FR');
  setLanguage('fr');
  expect(size(1.5 * GB)).toBe('1,5 Go');
  expect(size(null)).toBe('inconnue');
});

test('sizes are rounded for reading', () => {
  setLanguage('de');
  setRegion('de-CH');
  expect(size(1.5 * GB)).toBe('1.5 GB');
  expect(size(20 * GB)).toBe('20 GB');
  expect(size(5 * MB)).toBe('5 MB');
  expect(size(300)).toBe('1 MB');
  expect(size(1023.7 * MB)).toBe('1.0 GB');
  expect(size(9.97 * GB)).toBe('10 GB');
  expect(size(1200 * GB)).toBe('1200 GB');
});

test('no date is empty, a broken region does not break the app', () => {
  expect(date(null)).toBe('');
  expect(date('rubbish')).toBe('');
  setRegion('not a region');
  expect(date('2026-12-22')).toContain('2026');
});
