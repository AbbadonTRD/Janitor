import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { Reading } from '../bridge/types.ts';
import { Progress } from './reading.svelte.ts';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const step = (stage: Reading['stage'], milliseconds: number, done = 0, total = 0): Reading => ({ stage, done, total, milliseconds });

test('a short reading shows nothing but its end', () => {
  const progress = new Progress();
  progress.hear(step('registry', 0));
  vi.advanceTimersByTime(300);
  expect(progress.shown).toBeNull();
  progress.hear(step('done', 300));
  vi.advanceTimersByTime(1000);
  expect(progress.shown).toBeNull();
  expect(progress.finished).toBe(Date.now() - 1000);
});

test('stages change calmly, numbers at once', () => {
  const progress = new Progress();
  progress.hear(step('registry', 0));
  vi.advanceTimersByTime(400);
  expect(progress.shown?.stage).toBe('registry');
  progress.hear(step('store', 410));
  progress.hear(step('sizes', 420, 1, 40));
  expect(progress.shown?.stage).toBe('registry');
  vi.advanceTimersByTime(300);
  expect(progress.shown).toMatchObject({ stage: 'sizes', done: 1 });
  progress.hear(step('sizes', 800, 12, 40));
  expect(progress.shown?.done).toBe(12);
  progress.hear(step('done', 900));
  expect(progress.shown).toBeNull();
});
