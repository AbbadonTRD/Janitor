import { expect, test } from 'vitest';
import { sample } from '../../tests/samples.ts';
import type { Program, SortField } from '../bridge/types.ts';
import { drive, matches, view, type View } from './list.ts';

const probe: Program[] = [
  sample('hkcu:a', { name: 'Zebra', sizeKb: null, version: '10.0', installed: null, removal: 'silent' }),
  sample('hkcu:b', { name: 'äpfel', sizeKb: 5000, version: '9.2', installed: '2026-01-02', group: 'games', removal: 'steam' }),
  sample('hkcu:c', { name: 'Maus Werkzeug', publisher: 'Razer Inc.', sizeKb: 900, version: null, installed: '2025-12-30', group: 'drivers' }),
];
const all: View = { query: '', group: 'all', sort: { field: 'name', ascending: true } };
const names = (programs: Program[]) => programs.map((p) => p.name);

test('missing values always come last', () => {
  for (const ascending of [true, false]) {
    expect(view(probe, { ...all, sort: { field: 'size', ascending } }, 'de').at(-1)!.sizeKb).toBeNull();
    expect(view(probe, { ...all, sort: { field: 'version', ascending } }, 'de').at(-1)!.version).toBeNull();
    expect(view(probe, { ...all, sort: { field: 'installed', ascending } }, 'de').at(-1)!.installed).toBeNull();
  }
});

test('search finds name and publisher', () => {
  expect(names(view(probe, { ...all, query: '  RAZER ' }, 'de'))).toEqual(['Maus Werkzeug']);
  expect(names(view(probe, { ...all, query: 'ÄPF' }, 'de'))).toEqual(['äpfel']);
  expect(matches(probe, 'razer')).toBe(1);
});

test('group and search work together', () => {
  expect(names(view(probe, { ...all, group: 'games' }, 'de'))).toEqual(['äpfel']);
  expect(view(probe, { ...all, group: 'games', query: 'razer' }, 'de')).toEqual([]);
});

test('every column sorts the way people read it', () => {
  const order = (field: SortField, ascending: boolean) => names(view(probe, { ...all, sort: { field, ascending } }, 'de'));
  expect(order('name', true)).toEqual(['äpfel', 'Maus Werkzeug', 'Zebra']);
  expect(order('name', false)).toEqual(['Zebra', 'Maus Werkzeug', 'äpfel']);
  expect(order('version', true)).toEqual(['äpfel', 'Zebra', 'Maus Werkzeug']);
  expect(order('size', false)).toEqual(['äpfel', 'Maus Werkzeug', 'Zebra']);
  expect(order('installed', false)).toEqual(['äpfel', 'Maus Werkzeug', 'Zebra']);
  // From most to least work: Steam, own window, by itself.
  expect(order('removal', true)).toEqual(['äpfel', 'Maus Werkzeug', 'Zebra']);
});

test('equal values keep a steady order', () => {
  const same = ['c', 'a', 'b'].map((n) => sample(`hkcu:${n}`, { sizeKb: 7 }));
  expect(names(view(same, { ...all, sort: { field: 'size', ascending: false } }, 'de'))).toEqual(['a', 'b', 'c']);
});

test('view leaves the list alone', () => {
  const before = [...probe];
  view(probe, all, 'de');
  expect(probe).toEqual(before);
});

test('the missing drive comes from the folder or the command', () => {
  expect(drive(sample('hkcu:x', { location: 'E:\\Games\\X' }))).toBe('E:');
  expect(drive(sample('hkcu:x', { location: null, command: '"f:\\setup\\unins.exe" /S' }))).toBe('F:');
  expect(drive(sample('hkcu:x', { location: null, command: '\\\\nas\\share\\unins.exe' }))).toBe('\\\\nas');
});
