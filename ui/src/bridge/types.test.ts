import { expect, test } from 'vitest';
import contract from '../../../contract/start-data.json';
import { sampleRun } from '../../tests/samples.ts';
import { checkRemovePreview, checkRun, checkStartData } from './types.ts';

test('Rust and TypeScript mean the same', () => {
  expect(() => checkStartData(contract)).not.toThrow();
  expect(() => checkStartData({ ...contract, region: 1 })).toThrow('region');
});

test('the error names the wrong field, however deep it is', () => {
  const program = { ...contract.programs[0], removal: 'later' };
  expect(() => checkStartData({ ...contract, programs: [program] })).toThrow('programs[0].removal');
  expect(() => checkStartData({ ...contract, settings: { ...contract.settings, columns: [1, 2] } })).toThrow('settings.columns');
  expect(() => checkStartData({ ...contract, settings: { ...contract.settings, sort: { field: 'size' } } })).toThrow('settings.sort.ascending');
  expect(() => checkStartData(null)).toThrow('start data');
});

test('the own AI is off or one of the three', () => {
  const wants = (ai: unknown) => () => checkStartData({ ...contract, settings: { ...contract.settings, ai } });
  for (const ai of [null, { service: 'ollama', model: 'gemma4:12b' }, { service: 'claude', model: null }, { service: 'chatGpt', model: null }]) expect(wants(ai)).not.toThrow();
  expect(wants(undefined)).toThrow('settings.ai');
  expect(wants({ service: 'other', model: null })).toThrow('settings.ai.service');
  expect(wants({ service: 'ollama' })).toThrow('settings.ai.model');
});

test('a run and a preview are checked as well', () => {
  expect(checkRun(null)).toBeNull();
  expect(() => checkRun(sampleRun({ guide: { vendor: 'Steam', button: null, quiet: false, window: true, covers: [] } }))).not.toThrow();
  expect(() => checkRun({ ...sampleRun(), phase: 'later' })).toThrow('run.phase');
  expect(() => checkRun({ ...sampleRun(), alsoGone: undefined })).toThrow('run.alsoGone');
  const item = { id: 'a', removal: 'silent', settingsKb: null, running: [], asksAgain: false, others: ['Moon Race'], blocked: null };
  const preview = { items: [item], windows: 0, neededKb: 0, freeKb: 0, asksWindows: false, restorePoint: false };
  for (const blocked of [null, 'needsSetup', 'driveMissing', 'noCommand', 'itself']) expect(() => checkRemovePreview({ ...preview, items: [{ ...item, blocked }] })).not.toThrow();
  expect(() => checkRemovePreview({ ...preview, items: [{ ...item, blocked: 'moon' }] })).toThrow('preview.items[0].blocked');
  expect(() => checkRemovePreview({ ...preview, items: [{ ...item, others: undefined }] })).toThrow('preview.items[0].others');
});
