import { afterEach, expect, test, vi } from 'vitest';
import type { Update } from '../bridge/types.ts';
import { sampleUpdate } from '../../tests/samples.ts';

const answers: (() => Promise<Update[]>)[] = [];
vi.mock('../bridge/index.ts', () => ({ bridge: { updates: () => answers.shift()!() } }));
const { Updates } = await import('./updates.svelte.ts');
afterEach(() => void (answers.length = 0));

test('a failed check keeps the old list', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  answers.push(async () => [sampleUpdate('Alpha'), sampleUpdate('Alpha'), sampleUpdate('Beta', { unknownVersion: true })], async () => Promise.reject('offline'));
  const updates = new Updates();
  await updates.check();
  expect([updates.known.length, updates.unknown.length, updates.failed]).toEqual([1, 1, false]);
  const { checkedAt } = updates;
  await updates.check();
  expect([updates.known.length, updates.failed, updates.checkedAt]).toEqual([1, true, checkedAt]);
});

test('a change during a check leads to one more', async () => {
  let answer = (_: Update[]) => {};
  answers.push(() => new Promise((done) => (answer = done)), async () => []);
  const updates = new Updates();
  const first = updates.check();
  void updates.check();
  void updates.check();
  answer([sampleUpdate('Alpha')]);
  await first;
  expect(updates.list).toEqual([]);
  expect(answers).toHaveLength(0);
});
