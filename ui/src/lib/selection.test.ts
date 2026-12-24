import { beforeEach, expect, test } from 'vitest';
import { sample } from '../../tests/samples.ts';
import { Selection } from './selection.svelte.ts';

const programs = [sample('hkcu:a'), sample('hkcu:b'), sample('hkcu:unplugged', { removal: 'driveMissing' }), sample('hkcu:c')];
const ids = programs.map((p) => p.id);
let s: Selection;
beforeEach(() => {
  s = new Selection();
  s.follow(programs);
});

test('selection follows the program, not the row', () => {
  s.toggle('hkcu:b');
  s.follow([sample('hkcu:new'), sample('hkcu:b', { version: '2.0' })]);
  expect(s.list).toEqual(['hkcu:b']);
  s.follow([sample('hkcu:new')]);
  expect(s.list).toEqual([]);
});

test('a program on a missing drive cannot be selected', () => {
  s.toggle('hkcu:unplugged');
  expect(s.list).toEqual([]);
  s.set(ids, true);
  expect(s.list).toEqual(['hkcu:a', 'hkcu:b', 'hkcu:c']);
});

test('a selected program whose drive goes missing drops out', () => {
  s.toggle('hkcu:b');
  s.follow([sample('hkcu:b', { removal: 'driveMissing' })]);
  expect(s.list).toEqual([]);
});

test('clear can be undone until something else is selected', () => {
  s.toggle('hkcu:a');
  s.toggle('hkcu:b');
  s.clear();
  expect(s.list).toEqual([]);
  expect(s.cleared).toBe(2);
  s.undo();
  expect(s.list).toEqual(['hkcu:a', 'hkcu:b']);
  expect(s.cleared).toBe(0);
  s.clear();
  s.toggle('hkcu:c');
  expect(s.cleared).toBe(0);
});

test('undo brings back only what still exists', () => {
  s.toggle('hkcu:a');
  s.toggle('hkcu:b');
  s.clear();
  s.follow([sample('hkcu:b')]);
  expect(s.cleared).toBe(1);
  s.undo();
  expect(s.list).toEqual(['hkcu:b']);
});
