import { expect, test, vi } from 'vitest';
import { sampleBackup, sampleRun } from '../../tests/samples.ts';

vi.mock('../bridge/index.ts', () => ({ bridge: {} }));
const { pair } = await import('./history.svelte.ts');

test('each run finds its backup, a backup alone stays in the list', () => {
  const runs = [sampleRun({ id: 1, at: '2026-12-01T10:00:00', backup: 7 }), sampleRun({ id: 2, at: '2026-12-03T10:00:00', backup: 99 })];
  const past = pair(runs, [sampleBackup({ id: 7 }), sampleBackup({ id: 8, at: '2026-12-02T10:00:00' })]);
  expect(past.map((p) => [p.id, p.run?.id ?? null, p.backup?.id ?? null])).toEqual([[2, 2, null], [8, null, 8], [1, 1, 7]]);
});
