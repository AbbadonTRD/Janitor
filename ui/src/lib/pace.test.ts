import { expect, test } from 'vitest';
import { runItem, sampleRun } from '../../tests/samples.ts';
import { Pace, turn } from './pace.ts';

const MB = 1024;
const two = (first: 'running' | 'done' = 'running') => [runItem('A', { state: first }), runItem('B', { state: first === 'done' ? 'running' : 'waiting' })];

test('a download moves the whole run by what really arrived', () => {
  const pace = new Pace();
  const at = (doneKb: number) => pace.look(sampleRun({ kind: 'install', items: two(), live: { step: 'downloading', doneKb, totalKb: 100 } }), 0);
  expect(at(0)).toEqual({ share: 0.025, sure: 0.025 });
  expect(at(50).share).toBeCloseTo(0.175);
  expect(at(100).share).toBeCloseTo(0.325);
});

test('finished programs count in full, wherever the next one stands', () => {
  const run = sampleRun({ kind: 'install', items: two('done'), current: 1, live: null });
  expect(new Pace().look(run, 0)).toEqual({ share: 0.5, sure: 0.5 });
});

test('while an installer tells nothing it is an estimate that slows down and never arrives', () => {
  const pace = new Pace();
  const run = sampleRun({ kind: 'install', items: [runItem('A', { state: 'running' })], live: { step: 'installing', doneKb: MB, totalKb: MB } });
  const seen = [0, 3, 10, 60, 6000].map((seconds) => pace.look(run, seconds * 1000));
  // Only the part up to here is known.
  expect(new Set(seen.map((s) => s.sure))).toEqual(new Set([0.65]));
  for (let i = 1; i < seen.length; i++) expect(seen[i]!.share).toBeGreaterThan(seen[i - 1]!.share);
  expect(seen.at(-1)!.share).toBeLessThanOrEqual(0.95);
});

test('a removal counts the backup and then how much of the folder is gone', () => {
  const pace = new Pace();
  const items = [runItem('A', { state: 'running' })];
  expect(pace.look(sampleRun({ phase: 'consent', items, current: null }), 0).share).toBe(0);
  expect(pace.look(sampleRun({ phase: 'backup', items, live: { step: 'saving', doneKb: 5, totalKb: 10 } }), 0)).toEqual({ share: 0.125, sure: 0.125 });
  const half = pace.look(sampleRun({ items, live: { step: 'removing', doneKb: 5, totalKb: 10 } }), 0);
  expect(half.share).toBeCloseTo(0.25 + 0.75 * 0.5);
  expect(half.sure).toBe(half.share);
});

test('it never goes back, and the next run begins at the start', () => {
  const pace = new Pace();
  const run = sampleRun({ kind: 'update', items: [runItem('A', { state: 'running' })], live: { step: 'downloading', doneKb: 9, totalKb: 10 } });
  const far = pace.look(run, 0).share;
  // winget tries another way and loads again.
  expect(pace.look({ ...run, live: { step: 'preparing', doneKb: 0, totalKb: 0 } }, 0).share).toBe(far);
  expect(pace.look({ ...run, id: 2, live: null }, 0).share).toBe(0);
});

test('while another installation is in the way nothing moves', () => {
  const pace = new Pace();
  const run = sampleRun({ kind: 'update', items: [runItem('A', { state: 'running', note: 'busy' })], live: null });
  expect(pace.look(run, 0)).toEqual(pace.look(run, 60_000));
});

test('an estimate still moves after a minute, so that nothing looks stuck', () => {
  const pace = new Pace();
  const run = sampleRun({ kind: 'install', items: [runItem('A', { state: 'running' })], live: { step: 'installing', doneKb: 0, totalKb: 0 } });
  const [begin, minute, two] = [0, 60, 120].map((seconds) => pace.look(run, seconds * 1000).share);
  expect(minute!).toBeGreaterThan(begin!);
  expect(two! - minute!).toBeGreaterThan(0.01);
});

test('the helper only knows what has arrived, so a large app is expected to install longer', () => {
  const after = (doneKb: number) => {
    const pace = new Pace();
    const run = sampleRun({ kind: 'install', items: [runItem('A', { state: 'running' })], live: { step: 'installing', doneKb, totalKb: 0 } });
    pace.look(run, 0);
    return pace.look(run, 10_000).share;
  };
  expect(after(900 * MB)).toBeLessThan(after(5 * MB));
});

test('the bar knows which part of it belongs to the app that has its turn', () => {
  const four = ['A', 'B', 'C', 'D'].map((name, i) => runItem(name, { state: i === 0 ? 'done' : i === 1 ? 'running' : 'waiting' }));
  expect(turn(sampleRun({ kind: 'update', items: four, current: 1 }))).toEqual({ from: 0.25, to: 0.5 });
  // The backup has a part of its own, before the first program.
  expect(turn(sampleRun({ kind: 'remove', phase: 'backup', items: four, current: 1 }))).toEqual({ from: 0, to: 0.25 });
  expect(turn(sampleRun({ kind: 'remove', items: four.slice(0, 3), current: 1 }))).toEqual({ from: 0.5, to: 0.75 });
  // One app alone has the whole bar, there is nothing to tell apart.
  expect(turn(sampleRun({ kind: 'install', items: four.slice(0, 1), current: 0 }))).toBeNull();
  expect(turn(sampleRun({ kind: 'update', items: four, current: null }))).toBeNull();
});

test('removing a package has no backup, so it begins at the start', () => {
  const pace = new Pace();
  const run = sampleRun({ kind: 'uninstall', live: { step: 'installing', doneKb: 0, totalKb: 0 } });
  expect(pace.look(run, 0)).toEqual({ share: 0, sure: 0 });
  expect(pace.look(run, 12_000).share).toBeCloseTo(0.225);
  expect(turn(run)).toEqual({ from: 0, to: 0.5 });
});
