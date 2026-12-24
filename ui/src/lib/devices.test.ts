import { expect, test } from 'vitest';
import type { DeviceState } from '../bridge/types.ts';
import { sampleDevice } from '../../tests/samples.ts';
import { isUnsure, isWorthOpening, say } from './devices.ts';

test('only a comparison that worked says up to date', () => {
  const states: DeviceState[] = ['current', 'new', 'nothingNewer', 'notFound', 'couldNotCheck', 'askVendor', 'notChecked'];
  const said = states.map((state) => say(sampleDevice('Card', { state }))[0]);
  expect(new Set(said).size).toBe(states.length);
  expect(said.filter((key) => key === 'devCurrent')).toHaveLength(1);
  expect(states.filter((state) => isUnsure(sampleDevice('Card', { state })))).toEqual(['couldNotCheck', 'askVendor', 'notChecked']);
  expect(states.filter((state) => isWorthOpening(sampleDevice('Card', { state })))).toEqual(['new', 'couldNotCheck', 'askVendor']);
});

test('Windows Update knows a date, the vendor a version', () => {
  expect(say(sampleDevice('Card', { state: 'new', latest: '26.1' }))).toEqual(['devHasNew', { b: 'AMD', x: '26.1' }]);
  expect(say(sampleDevice('Net', { state: 'new', latest: '2026-11-02', opens: 'windowsUpdate' }))[0]).toBe('devHasNewFrom');
});
