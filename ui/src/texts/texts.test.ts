import { expect, test } from 'vitest';
import rules from '../../../rules/apps.json';
import { extras } from '../../../rules/extras.json';
import { APPS } from './apps.ts';
import { de } from './de.ts';
import { en } from './en.ts';
import { fr } from './fr.ts';
import { it } from './it.ts';
import { setLanguage, t, type Key } from './index.svelte.ts';

const keys = Object.keys(de) as Key[];
const parts = (entry: unknown): string[] => (typeof entry === 'string' ? [entry] : Object.values(entry as object));
const all = (texts: object): string[] => Object.values(texts).flatMap(parts);
/** Plural or not, and which placeholders each form has. */
const form = (entry: unknown) => ({
  plural: typeof entry !== 'string',
  placeholders: parts(entry).map((s) => [...s.matchAll(/\{(\w)\}/g)].map((m) => m[1]).sort()),
});

test('all languages have the same keys, placeholders and plural forms', () => {
  for (const other of [en, fr, it]) {
    expect(Object.keys(other)).toEqual(keys);
    for (const key of keys) expect(form(other[key]), key).toEqual(form(de[key]));
  }
});

test('house style', () => {
  for (const s of all(de)) expect(s).not.toMatch(/[ß–—"]/);
  for (const other of [en, fr, it]) for (const s of all(other)) expect(s).not.toMatch(/[–—"]/);
});

test('every picked app is described in every language', () => {
  expect(Object.keys(APPS).sort()).toEqual([...rules.apps, ...extras].map((a) => a.id).sort());
  for (const [id, lines] of Object.entries(APPS)) for (const line of lines) expect(line, id).toMatch(/^[^ß–—"]+$/);
});

test('plural', () => {
  setLanguage('de');
  expect(t('selected', { n: 1 })).toBe('1 Programm ausgewählt');
  expect(t('selected', { n: 2 })).toBe('2 Programme ausgewählt');
  setLanguage('fr');
  expect(t('selected', { n: 0 })).toBe('0 programme sélectionné');
});

test('French puts narrow spaces inside quotes but never touches a program name', () => {
  setLanguage('fr');
  expect(t('nothingFound', { x: 'What ?' })).toBe('Aucun résultat pour «\u202fWhat ?\u202f».');
});

test('a value is never read as a placeholder', () => {
  setLanguage('de');
  expect(t('nothingInGroup', { g: '{x}', x: 'abc' })).toBe('Unter «{x}» gibt es nichts zu «abc», in allen Programmen schon.');
});
