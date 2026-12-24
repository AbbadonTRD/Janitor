import { expect, test } from 'vitest';
import { Picker } from './picker.ts';

const ids = ['a', 'b', 'c', 'd'];
const shift = (on: boolean) => ({ shiftKey: on }) as MouseEvent;

test('Shift reaches from the last click in both directions', () => {
  const picker = new Picker();
  picker.keys(shift(true));
  // Nothing was clicked before.
  expect(picker.reach(ids, 'c')).toEqual(['c']);
  expect(picker.reach(ids, 'a')).toEqual(['a', 'b', 'c']);
  picker.keys(shift(false));
  expect(picker.reach(ids, 'd')).toEqual(['d']);
  picker.keys(shift(true));
  // The start is no longer in view.
  expect(picker.reach(['a', 'b'], 'b')).toEqual(['b']);
});
