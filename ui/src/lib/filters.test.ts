import { expect, test } from 'vitest';
import { sample } from '../../tests/samples.ts';
import { counts, filtered } from './filters.ts';

const programs = [
  sample('hkcu:web', { kind: 'store' }),
  sample('hkcu:chat'),
  sample('hkcu:rest', { removal: 'entryOnly' }),
];
const known = { memory: { 'hkcu:web': 2048, 'hkcu:chat': 1024 }, traits: { autostart: ['hkcu:chat', 'hkcu:gone'], browsers: ['hkcu:web'] } };
const ids = (...on: Parameters<typeof filtered>[1]) => filtered(programs, on, known).map((p) => p.id);

test('several filters act together', () => {
  expect(ids()).toHaveLength(3);
  expect(ids('running')).toEqual(['hkcu:web', 'hkcu:chat']);
  expect(ids('running', 'autostart')).toEqual(['hkcu:chat']);
  expect(ids('running', 'entryOnly')).toEqual([]);
});

test('each filter counts what is really in the list', () => {
  expect(counts(programs, known)).toEqual({ running: 2, autostart: 1, browsers: 1, store: 1, entryOnly: 1 });
});
