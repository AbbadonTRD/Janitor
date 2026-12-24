import { expect, test } from 'vitest';
import { cardAt, ringAt } from './intro.ts';

const card = { width: 300, height: 200 };
const at = (left: number, top: number, right: number, bottom: number) => cardAt({ left, top, right, bottom }, card, 1000, 700);

test('the card stands beside the ring and never on it', () => {
  expect(cardAt(null, card, 1000, 700)).toEqual({ x: 350, y: 250 });
  expect(at(10, 300, 200, 340)).toEqual({ x: 216, y: 220 });
  expect(at(700, 40, 996, 696)).toEqual({ x: 384, y: 268 });
  expect(at(10, 100, 990, 200)).toEqual({ x: 350, y: 216 });
  expect(at(10, 400, 990, 690)).toEqual({ x: 350, y: 184 });
});

test('it stays in the window', () => {
  expect(at(10, 80, 200, 110)).toEqual({ x: 12, y: 126 });
  expect(at(10, 40, 990, 690)).toEqual({ x: 350, y: 52 });
  expect(ringAt({ left: 0, top: 0, right: 1000, bottom: 700 }, 1000, 700)).toEqual({ left: 2, top: 2, right: 998, bottom: 698 });
});
